export type DiffLineKind = 'meta' | 'hunk' | 'add' | 'del' | 'context';

export interface ParsedDiffLine {
  kind: DiffLineKind;
  oldLine: number | null;
  newLine: number | null;
  text: string;
}

const HUNK_HEADER_RE = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/;

/**
 * Parses a unified diff string into structured lines with old/new line numbers.
 * Runs in a single O(N) pass and handles headers, hunks, truncation notices,
 * and content lines that begin with `---` or `+++` inside a hunk.
 */
export function parseUnifiedDiff(diffText: string): ParsedDiffLine[] {
  if (!diffText) return [];

  const normalized = diffText.replace(/\r\n/g, '\n');
  const trimmed = normalized.endsWith('\n') ? normalized.slice(0, -1) : normalized;
  if (!trimmed) return [];

  const rawLines = trimmed.split('\n');
  const result: ParsedDiffLine[] = [];
  let inHunk = false;
  let oldNum = 0;
  let newNum = 0;

  for (const line of rawLines) {
    if (line.startsWith('@@')) {
      const match = HUNK_HEADER_RE.exec(line);
      if (match) {
        oldNum = Number(match[1]);
        newNum = Number(match[2]);
        inHunk = true;
      }
      result.push({ kind: 'hunk', oldLine: null, newLine: null, text: line });
      continue;
    }

    if (
      (!inHunk && (line.startsWith('---') || line.startsWith('+++'))) ||
      line.startsWith('\\ No newline at end of file') ||
      line.startsWith('... [diff truncated')
    ) {
      result.push({ kind: 'meta', oldLine: null, newLine: null, text: line });
      continue;
    }

    if (inHunk) {
      if (line.startsWith('+')) {
        result.push({ kind: 'add', oldLine: null, newLine: newNum++, text: line });
      } else if (line.startsWith('-')) {
        result.push({ kind: 'del', oldLine: oldNum++, newLine: null, text: line });
      } else {
        result.push({ kind: 'context', oldLine: oldNum++, newLine: newNum++, text: line });
      }
    } else {
      result.push({ kind: 'meta', oldLine: null, newLine: null, text: line });
    }
  }

  return result;
}
