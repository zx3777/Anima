use anyhow::{bail, Context, Result};
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::expand_tilde;

#[derive(Debug, Clone)]
pub struct PathSandbox {
    roots: Vec<PathBuf>,
    read_only_roots: Vec<PathBuf>,
}

fn canonicalize_dir_list(raw_roots: &[String], label: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for raw in raw_roots {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let expanded = expand_tilde(Path::new(trimmed));
        match fs::canonicalize(&expanded) {
            Ok(canon) if canon.is_dir() => {
                if !out.contains(&canon) {
                    out.push(canon);
                }
            }
            Ok(_) => {
                tracing::warn!(
                    "{label} is not a directory, skipping: {}",
                    expanded.display()
                );
            }
            Err(err) => {
                tracing::warn!(
                    "{label} does not exist or cannot be canonicalized ({}): {}",
                    expanded.display(),
                    err
                );
            }
        }
    }
    out
}

impl PathSandbox {
    pub fn new(raw_roots: &[String]) -> Result<Self> {
        Self::with_read_only_roots(raw_roots, &[])
    }

    pub fn with_read_only_roots(raw_roots: &[String], raw_ro_roots: &[String]) -> Result<Self> {
        let roots = canonicalize_dir_list(raw_roots, "allowed_root");
        let read_only_roots = canonicalize_dir_list(raw_ro_roots, "read_only_root");
        Ok(Self {
            roots,
            read_only_roots,
        })
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    pub fn read_only_roots(&self) -> &[PathBuf] {
        &self.read_only_roots
    }

    /// Validate, canonicalize, and hot-add a new allowed root directory at runtime.
    pub fn add_root(&mut self, raw_root: &str) -> Result<PathBuf> {
        let trimmed = raw_root.trim();
        if trimmed.is_empty() {
            bail!("root path must not be empty");
        }
        if trimmed.contains('\0') {
            bail!("root path contains invalid NUL byte");
        }
        let expanded = expand_tilde(Path::new(trimmed));
        let canon = fs::canonicalize(&expanded).with_context(|| {
            format!(
                "allowed_root does not exist or cannot be canonicalized: {}",
                expanded.display()
            )
        })?;
        if !canon.is_dir() {
            bail!("allowed_root is not a directory: {}", canon.display());
        }
        if !self.roots.contains(&canon) {
            self.roots.push(canon.clone());
        }
        Ok(canon)
    }

    pub fn primary_root(&self) -> Result<&Path> {
        self.roots.first().map(|p| p.as_path()).ok_or_else(|| {
            anyhow::anyhow!("no valid allowed_roots configured in security.allowed_roots")
        })
    }

    fn prepare_candidate(&self, raw: &str) -> Result<PathBuf> {
        if raw.trim().is_empty() {
            bail!("path must not be empty");
        }
        if raw.contains('\0') {
            bail!("path contains invalid NUL byte");
        }
        let expanded = expand_tilde(Path::new(raw));
        if expanded.is_absolute() {
            Ok(expanded)
        } else {
            let base = self.primary_root()?;
            Ok(base.join(expanded))
        }
    }

    fn verify_within_roots(&self, canonical: &Path) -> Result<()> {
        if self.roots.is_empty() {
            bail!("no valid allowed_roots configured in security.allowed_roots");
        }
        if self.roots.iter().any(|root| canonical.starts_with(root)) {
            return Ok(());
        }
        if self
            .read_only_roots
            .iter()
            .any(|root| canonical.starts_with(root))
        {
            bail!(
                "path '{}' is inside read_only_roots and cannot be modified, deleted, or executed",
                canonical.display()
            );
        }
        let roots_list = self
            .roots
            .iter()
            .map(|r| r.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        bail!(
            "path '{}' escapes configured allowed_roots ([{}]). Call propose_capability with kind=\"add_root\" to request access to another directory.",
            canonical.display(),
            roots_list
        )
    }

    fn verify_within_readable_roots(&self, canonical: &Path) -> Result<()> {
        if self.roots.iter().any(|root| canonical.starts_with(root))
            || self
                .read_only_roots
                .iter()
                .any(|root| canonical.starts_with(root))
        {
            return Ok(());
        }
        self.verify_within_roots(canonical)
    }

    /// Resolve an existing path for read-only inspection (allows both `allowed_roots`
    /// and `read_only_roots`).
    pub fn resolve_for_read(&self, raw: &str) -> Result<PathBuf> {
        let candidate = self.prepare_candidate(raw)?;
        let canonical = fs::canonicalize(&candidate).with_context(|| {
            format!(
                "path does not exist or is inaccessible: {}",
                candidate.display()
            )
        })?;
        self.verify_within_readable_roots(&canonical)?;
        Ok(canonical)
    }

    /// Resolve an existing path (file or directory), following symlinks via `canonicalize`,
    /// and verify it lies inside one of `allowed_roots` (writable roots only).
    pub fn resolve_existing(&self, raw: &str) -> Result<PathBuf> {
        let candidate = self.prepare_candidate(raw)?;
        let canonical = fs::canonicalize(&candidate).with_context(|| {
            format!(
                "path does not exist or is inaccessible: {}",
                candidate.display()
            )
        })?;
        self.verify_within_roots(&canonical)?;
        Ok(canonical)
    }

    /// Resolve a path intended for writing/creation.
    /// - If the target exists, canonicalize it directly (so symlinks cannot escape).
    /// - If it does not exist, canonicalize its deepest existing ancestor, reject any `..`
    ///   component in the non-existent tail, and verify the joined path stays inside `allowed_roots`.
    pub fn resolve_for_write(&self, raw: &str) -> Result<PathBuf> {
        let candidate = self.prepare_candidate(raw)?;
        if candidate.exists() || fs::symlink_metadata(&candidate).is_ok() {
            // Check symlink target via canonicalize if it resolves; if it's a dangling symlink,
            // reject it because its target is unverified.
            let canonical = fs::canonicalize(&candidate).with_context(|| {
                format!(
                    "cannot resolve existing target (dangling symlink?): {}",
                    candidate.display()
                )
            })?;
            self.verify_within_roots(&canonical)?;
            return Ok(canonical);
        }

        // Walk up ancestors until we find one that exists on disk.
        let mut tail_parts: Vec<std::ffi::OsString> = Vec::new();
        let mut cursor = candidate.as_path();

        loop {
            if cursor.exists() {
                let canon_ancestor = fs::canonicalize(cursor).with_context(|| {
                    format!("failed to canonicalize ancestor {}", cursor.display())
                })?;
                self.verify_within_roots(&canon_ancestor)?;

                let mut resolved = canon_ancestor;
                for part in tail_parts.into_iter().rev() {
                    resolved.push(part);
                }
                self.verify_within_roots(&resolved)?;
                return Ok(resolved);
            }

            let Some(file_name) = cursor.file_name() else {
                bail!("cannot resolve ancestor for path '{}'", candidate.display());
            };
            let name_str = file_name.to_string_lossy();
            if name_str == ".." {
                bail!("path traversal '..' is not allowed in non-existent path segments");
            }
            if name_str != "." {
                tail_parts.push(file_name.to_os_string());
            }
            let Some(parent) = cursor.parent() else {
                bail!(
                    "cannot find existing ancestor for path '{}'",
                    candidate.display()
                );
            };
            cursor = parent;
        }
    }

    pub fn is_root_dir(&self, canonical: &Path) -> bool {
        self.roots.iter().any(|r| r == canonical)
    }
}

#[derive(Debug, Clone)]
pub struct CommandGuard {
    patterns: Vec<(String, Regex)>,
}

impl CommandGuard {
    pub fn new(raw_patterns: &[String]) -> Result<Self> {
        let mut patterns = Vec::with_capacity(raw_patterns.len());
        for pat in raw_patterns {
            let re = Regex::new(pat)
                .with_context(|| format!("invalid blocked_command_patterns regex: {pat}"))?;
            patterns.push((pat.clone(), re));
        }
        Ok(Self { patterns })
    }

    pub fn check(&self, command_line: &str) -> Result<()> {
        for (raw_pat, re) in &self.patterns {
            if re.is_match(command_line) {
                bail!("command blocked by security policy (matched pattern: {raw_pat})");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_roots_allow_read_and_block_write_or_exec() {
        let id = uuid::Uuid::new_v4().simple();
        let base = std::env::temp_dir().join(format!("anima_ro_test_{id}"));
        let rw_dir = base.join("workspace");
        let ro_dir = base.join("skills");
        fs::create_dir_all(&rw_dir).unwrap();
        fs::create_dir_all(&ro_dir).unwrap();
        let rw_file = rw_dir.join("main.rs");
        let ro_file = ro_dir.join("SKILL.md");
        fs::write(&rw_file, "fn main() {}").unwrap();
        fs::write(&ro_file, "# REA").unwrap();

        let sb = PathSandbox::with_read_only_roots(
            &[rw_dir.to_string_lossy().to_string()],
            &[ro_dir.to_string_lossy().to_string()],
        )
        .unwrap();

        assert!(sb.resolve_for_read(&ro_file.to_string_lossy()).is_ok());
        assert!(sb.resolve_existing(&ro_file.to_string_lossy()).is_err());
        assert!(sb.resolve_for_write(&ro_file.to_string_lossy()).is_err());
        let new_ro = ro_dir.join("new.md");
        assert!(sb.resolve_for_write(&new_ro.to_string_lossy()).is_err());

        assert!(sb.resolve_for_read(&rw_file.to_string_lossy()).is_ok());
        assert!(sb.resolve_existing(&rw_file.to_string_lossy()).is_ok());
        assert!(sb.resolve_for_write(&rw_file.to_string_lossy()).is_ok());

        let _ = fs::remove_dir_all(&base);
    }
}
