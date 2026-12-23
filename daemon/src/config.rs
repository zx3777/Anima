use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::util::atomic_write;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimaConfig {
    pub server: ServerConfig,
    pub security: SecurityConfig,
    pub exec: ExecConfig,
    pub forge: ForgeConfig,
    pub snapshots: SnapshotsConfig,
    pub upstreams: Vec<UpstreamConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamConfig {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default = "default_upstream_enabled")]
    pub enabled: bool,
    #[serde(default = "default_upstream_timeout_ms")]
    pub timeout_ms: u64,
}

fn default_upstream_enabled() -> bool {
    true
}

fn default_upstream_timeout_ms() -> u64 {
    30_000
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub auth_token: String,
    pub allowed_origins: Vec<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 3006,
            auth_token: String::new(),
            allowed_origins: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    pub allowed_roots: Vec<String>,
    pub read_only_roots: Vec<String>,
    pub allow_permanent_delete: bool,
    pub blocked_command_patterns: Vec<String>,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            allowed_roots: default_allowed_roots(),
            read_only_roots: Vec::new(),
            allow_permanent_delete: false,
            blocked_command_patterns: default_blocked_command_patterns(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ExecConfig {
    pub default_timeout_ms: u64,
    pub max_timeout_ms: u64,
    pub max_output_bytes: usize,
}

impl Default for ExecConfig {
    fn default() -> Self {
        Self {
            default_timeout_ms: 30_000,
            max_timeout_ms: 120_000,
            max_output_bytes: 65_536,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ForgeConfig {
    pub default_timeout_ms: u64,
    pub max_timeout_ms: u64,
    pub allowed_runtimes: Vec<String>,
}

impl Default for ForgeConfig {
    fn default() -> Self {
        Self {
            default_timeout_ms: 30_000,
            max_timeout_ms: 120_000,
            allowed_runtimes: vec![
                "python3".to_string(),
                "python".to_string(),
                "bash".to_string(),
                "sh".to_string(),
                "pwsh".to_string(),
                "powershell".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SnapshotsConfig {
    pub enabled: bool,
    pub max_entries: usize,
    pub max_total_bytes: usize,
    pub max_file_bytes: usize,
    pub snapshot_exec_command: bool,
    pub exec_snapshot_timeout_ms: u64,
    pub exec_snapshot_max_files: usize,
    pub exec_snapshot_compression: u8,
    pub exec_shadow_max_bytes: u64,
    pub exec_shadow_total_max_bytes: u64,
    pub exec_shadow_max_objects: usize,
    pub exec_snapshot_reuse_index: bool,
    pub exec_snapshot_cold_timeout_ms: u64,
    pub exec_snapshot_respect_autocrlf: bool,
    pub exec_shadow_excludes: Vec<String>,
}

impl Default for SnapshotsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_entries: 100,
            max_total_bytes: 50 * 1024 * 1024,
            max_file_bytes: 2 * 1024 * 1024,
            snapshot_exec_command: true,
            exec_snapshot_timeout_ms: 3_000,
            exec_snapshot_max_files: 50,
            exec_snapshot_compression: 1,
            exec_shadow_max_bytes: 100 * 1024 * 1024,
            exec_shadow_total_max_bytes: 1024 * 1024 * 1024,
            exec_shadow_max_objects: 8_192,
            exec_snapshot_reuse_index: true,
            exec_snapshot_cold_timeout_ms: 15_000,
            exec_snapshot_respect_autocrlf: true,
            exec_shadow_excludes: default_exec_shadow_excludes(),
        }
    }
}

pub fn default_exec_shadow_excludes() -> Vec<String> {
    [
        ".git/",
        "node_modules/",
        ".venv/",
        "venv/",
        "__pycache__/",
        "target/",
        "dist/",
        "build/",
        ".next/",
        ".nuxt/",
        ".cache/",
        ".idea/",
        ".DS_Store",
        "*.exe",
        "*.dll",
        "*.so",
        "*.dylib",
        "*.pdb",
        "*.o",
        "*.a",
        "*.zip",
        "*.tar",
        "*.gz",
        "*.7z",
        "*.rar",
        "*.mp4",
        "*.mkv",
        "*.mov",
        "*.avi",
        "*.mp3",
        "*.wav",
        "*.png",
        "*.jpg",
        "*.jpeg",
        "*.gif",
        "*.webp",
        "*.ico",
        "*.pdf",
        "*.bin",
        "*.onnx",
        "*.pt",
        "*.safetensors",
        "*.sqlite",
        "*.db",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

pub fn default_allowed_roots() -> Vec<String> {
    if let Ok(cwd) = std::env::current_dir() {
        return vec![cwd.to_string_lossy().to_string()];
    }
    if let Some(home) = dirs::home_dir() {
        return vec![home.to_string_lossy().to_string()];
    }
    vec![".".to_string()]
}

pub fn default_blocked_command_patterns() -> Vec<String> {
    vec![
        r"(?i)\brm\s+(-[a-z]*[rf][a-z]*\s+)+(/|~/?)(\s|$|\*)".to_string(),
        r"(?i)\bmkfs(\.[a-z0-9]+)?\b".to_string(),
        r"(?i)\bdd\b.*\bof=/dev/".to_string(),
        r":\(\)\s*\{\s*:\|:&\s*\};:".to_string(),
        r"(?i)\b(shutdown|reboot|halt|poweroff)\b".to_string(),
        r">\s*/dev/(sd[a-z]|nvme[0-9]+|disk[0-9]+)".to_string(),
    ]
}

/// Resolve the Anima home directory: CLI `--home` -> `ANIMA_HOME` env -> `~/.anima`.
pub fn resolve_home(override_home: Option<&Path>) -> Result<PathBuf> {
    if let Some(p) = override_home {
        return Ok(expand_tilde(p));
    }
    if let Ok(env_home) = std::env::var("ANIMA_HOME") {
        if !env_home.trim().is_empty() {
            return Ok(expand_tilde(Path::new(&env_home)));
        }
    }
    let home = dirs::home_dir().context("cannot determine user home directory")?;
    Ok(home.join(".anima"))
}

pub fn expand_tilde(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if raw == "~" {
        if let Some(h) = dirs::home_dir() {
            return h;
        }
    } else if let Some(rest) = raw.strip_prefix("~/") {
        if let Some(h) = dirs::home_dir() {
            return h.join(rest);
        }
    }
    path.to_path_buf()
}

pub fn config_file_path(home: &Path) -> PathBuf {
    home.join("config.toml")
}

pub fn tools_dir_path(home: &Path) -> PathBuf {
    home.join("tools")
}

pub fn logs_dir_path(home: &Path) -> PathBuf {
    home.join("logs")
}

pub fn snapshots_dir_path(home: &Path) -> PathBuf {
    home.join("snapshots")
}

pub fn save_config(home: &Path, cfg: &AnimaConfig) -> Result<()> {
    fs::create_dir_all(home)?;
    let cfg_path = config_file_path(home);
    let rendered = toml::to_string_pretty(cfg).context("failed to serialize AnimaConfig")?;
    let header = "# Anima daemon configuration\n\
                  # Edit allowed_roots or upstreams, or grant capabilities live via Anima Bridge.\n\n";
    atomic_write(&cfg_path, format!("{header}{rendered}").as_bytes())
        .with_context(|| format!("failed to write {}", cfg_path.display()))?;
    Ok(())
}

/// Initialize `~/.anima/config.toml` and `~/.anima/tools/`.
pub fn init_home(home: &Path, roots: &[PathBuf], force: bool) -> Result<AnimaConfig> {
    fs::create_dir_all(home)
        .with_context(|| format!("failed to create Anima home directory {}", home.display()))?;
    let tools_dir = tools_dir_path(home);
    fs::create_dir_all(&tools_dir)
        .with_context(|| format!("failed to create tools directory {}", tools_dir.display()))?;

    let cfg_path = config_file_path(home);
    if cfg_path.exists() && !force {
        return load_from_file(&cfg_path);
    }

    let mut cfg = AnimaConfig::default();
    if !roots.is_empty() {
        cfg.security.allowed_roots = roots
            .iter()
            .map(|r| expand_tilde(r).to_string_lossy().to_string())
            .collect();
    }

    let rendered = toml::to_string_pretty(&cfg).context("failed to serialize default config")?;
    let header = "# Anima daemon configuration\n\
                  # Edit allowed_roots to control filesystem and exec_command sandbox boundaries.\n\n";
    atomic_write(&cfg_path, format!("{header}{rendered}").as_bytes())
        .with_context(|| format!("failed to write {}", cfg_path.display()))?;

    Ok(cfg)
}

pub fn load_from_file(path: &Path) -> Result<AnimaConfig> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read config file {}", path.display()))?;
    let cfg: AnimaConfig = toml::from_str(&raw)
        .with_context(|| format!("failed to parse config file {}", path.display()))?;
    Ok(cfg)
}

pub fn load_or_init(home: &Path, cli_roots: &[PathBuf]) -> Result<AnimaConfig> {
    let cfg_path = config_file_path(home);
    let mut cfg = if cfg_path.exists() {
        fs::create_dir_all(tools_dir_path(home))?;
        load_from_file(&cfg_path)?
    } else {
        init_home(home, cli_roots, false)?
    };

    if !cli_roots.is_empty() && cfg_path.exists() {
        // Explicit `--root` flags override configured roots for this run.
        cfg.security.allowed_roots = cli_roots
            .iter()
            .map(|r| expand_tilde(r).to_string_lossy().to_string())
            .collect();
    }

    Ok(cfg)
}
