import assert from 'node:assert/strict';
import { test } from 'node:test';
import { extractTurnSummary, formatSummaryPreview, groupSnapshotsByTurn } from '../src/shared/snapshotGroups.ts';
import type { SnapshotRecord } from '../src/shared/types.ts';

function makeSnap(partial: Partial<SnapshotRecord> & { id: string; path: string }): SnapshotRecord {
  return {
    timestamp_ms: 1000,
    tool: 'edit_file',
    existed: true,
    added_lines: 1,
    removed_lines: 0,
    bytes_before: 10,
    bytes_after: 12,
    restorable: true,
    ...partial,
  };
}

test('groups snapshots with matching turn_id and keeps legacy snapshots standalone', () => {
  const snaps: SnapshotRecord[] = [
    makeSnap({ id: 's3', path: 'b.py', turn_id: 't2', turn_round: 2, added_lines: 5, removed_lines: 2, timestamp_ms: 3000 }),
    makeSnap({ id: 's2', path: 'a.py', turn_id: 't2', turn_round: 2, added_lines: 3, removed_lines: 1, timestamp_ms: 2500 }),
    makeSnap({ id: 's1', path: 'a.py', turn_id: 't2', turn_round: 2, added_lines: 1, removed_lines: 0, timestamp_ms: 2000 }),
    makeSnap({ id: 's0', path: 'old.py', timestamp_ms: 1000 }),
  ];

  const groups = groupSnapshotsByTurn(snaps);
  assert.equal(groups.length, 2);

  assert.equal(groups[0].isTurnGroup, true);
  assert.equal(groups[0].turnId, 't2');
  assert.equal(groups[0].turnRound, 2);
  assert.equal(groups[0].items.length, 3);
  assert.equal(groups[0].fileCount, 2);
  assert.equal(groups[0].totalAdded, 9);
  assert.equal(groups[0].totalRemoved, 3);
  assert.equal(groups[0].latestTimestampMs, 3000);

  assert.equal(groups[1].isTurnGroup, false);
  assert.equal(groups[1].items.length, 1);
  assert.equal(groups[1].items[0].id, 's0');
});

test('extracts clean 20-char summary from markdown assistant reply', () => {
  assert.equal(extractTurnSummary('### 已完成\n\n已重构登录模块并补齐所有单元测试，现在全部通过。', 20), '已完成 已重构登录模块并补齐所有单元测试…');
  assert.equal(extractTurnSummary('改好了！', 20), '改好了！');
  assert.equal(extractTurnSummary('```js\nconst a = 1;\n```'), '');
});

test('truncates long summary to 20-char preview', () => {
  const full = extractTurnSummary('已重构登录模块并补齐所有单元测试，现在全部通过。', 200);
  assert.equal(full, '已重构登录模块并补齐所有单元测试，现在全部通过。');
  assert.equal(formatSummaryPreview(full, 20), '已重构登录模块并补齐所有单元测试，现在全…');
});

test('extractTurnSummary strips leading assistant speaker prefix', () => {
  assert.equal(
    extractTurnSummary('Gemini 说 已通过原子批量编辑完成修改', 20),
    '已通过原子批量编辑完成修改',
  );
  assert.equal(
    extractTurnSummary('Gemini said: Updated all three README files.', 20),
    'Updated all three RE…',
  );
});
