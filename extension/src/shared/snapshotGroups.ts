import type { SnapshotRecord } from './types.ts';

export interface SnapshotTurnGroup {
  key: string;
  isTurnGroup: boolean;
  turnId?: string;
  turnRound?: number;
  turnSummary?: string;
  items: SnapshotRecord[];
  fileCount: number;
  totalAdded: number;
  totalRemoved: number;
  restorableCount: number;
  latestTimestampMs: number;
}

/**
 * Groups snapshots sharing the same `turn_id` into collapsible round buckets while
 * preserving newest-first order. Legacy snapshots without `turn_id` remain
 * standalone single-item groups.
 */
export function groupSnapshotsByTurn(snapshots: SnapshotRecord[]): SnapshotTurnGroup[] {
  const groups: SnapshotTurnGroup[] = [];
  const byTurn = new Map<string, SnapshotTurnGroup>();

  for (const snap of snapshots) {
    const turnId = snap.turn_id?.trim();
    if (turnId) {
      let group = byTurn.get(turnId);
      if (!group) {
        group = {
          key: `turn:${turnId}`,
          isTurnGroup: true,
          turnId,
          turnRound: snap.turn_round,
          turnSummary: snap.turn_summary,
          items: [],
          fileCount: 0,
          totalAdded: 0,
          totalRemoved: 0,
          restorableCount: 0,
          latestTimestampMs: snap.timestamp_ms,
        };
        byTurn.set(turnId, group);
        groups.push(group);
      } else {
        if (group.turnRound === undefined && snap.turn_round !== undefined) {
          group.turnRound = snap.turn_round;
        }
        if (!group.turnSummary && snap.turn_summary) {
          group.turnSummary = snap.turn_summary;
        }
      }
      group.items.push(snap);
    } else {
      groups.push({
        key: `single:${snap.id}`,
        isTurnGroup: false,
        items: [snap],
        fileCount: 1,
        totalAdded: snap.restorable ? snap.added_lines : 0,
        totalRemoved: snap.restorable ? snap.removed_lines : 0,
        restorableCount: snap.restorable ? 1 : 0,
        latestTimestampMs: snap.timestamp_ms,
      });
    }
  }

  for (const group of groups) {
    if (!group.isTurnGroup) continue;
    const files = new Set<string>();
    let added = 0;
    let removed = 0;
    let restorable = 0;
    let latest = 0;
    for (const item of group.items) {
      files.add(item.path);
      if (item.restorable) {
        added += item.added_lines;
        removed += item.removed_lines;
        restorable += 1;
      }
      if (item.timestamp_ms > latest) latest = item.timestamp_ms;
    }
    group.fileCount = files.size;
    group.totalAdded = added;
    group.totalRemoved = removed;
    group.restorableCount = restorable;
    group.latestTimestampMs = latest;
  }

  return groups;
}

/**
 * Extracts a clean, compact summary (default 20 Unicode characters) from the
 * assistant's final non-tool reply text for display on collapsed turn cards.
 */
export function extractTurnSummary(replyText: string, maxChars = 20): string {
  const withoutFences = replyText.replace(/```[\s\S]*?```/g, ' ');
  const cleaned = withoutFences
    .replace(/^\s*[#>*\-`]+\s*/gm, '')
    .replace(/[*_`~]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/^(?:Gemini|ChatGPT|Claude)\s*(?:说|說|said)\s*[:：]?\s*/i, '')
    .trim();
  if (!cleaned) return '';
  const chars = [...cleaned];
  if (chars.length <= maxChars) return cleaned;
  return `${chars.slice(0, maxChars).join('')}…`;
}

/**
 * Returns a short preview (default 20 Unicode characters) of a saved turn summary.
 */
export function formatSummaryPreview(summary: string, maxChars = 20): string {
  const chars = [...summary];
  if (chars.length <= maxChars) return summary;
  return `${chars.slice(0, maxChars).join('')}…`;
}
