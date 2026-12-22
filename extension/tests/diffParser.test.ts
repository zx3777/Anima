import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseUnifiedDiff } from '../src/shared/diffParser.ts';

test('parses unified diff with accurate old and new line numbers across hunks', () => {
  const diff = [
    '--- a/app.py',
    '+++ b/app.py',
    '@@ -10,4 +10,5 @@ def main():',
    ' line10',
    '-old11',
    '+new11a',
    '+new11b',
    ' line12',
    '@@ -30,2 +31,2 @@',
    '-foo',
    '+bar',
    '\\ No newline at end of file',
    '',
  ].join('\n');

  const lines = parseUnifiedDiff(diff);
  assert.equal(lines.length, 12);

  assert.deepEqual(lines[0], { kind: 'meta', oldLine: null, newLine: null, text: '--- a/app.py' });
  assert.deepEqual(lines[1], { kind: 'meta', oldLine: null, newLine: null, text: '+++ b/app.py' });
  assert.deepEqual(lines[2], { kind: 'hunk', oldLine: null, newLine: null, text: '@@ -10,4 +10,5 @@ def main():' });
  assert.deepEqual(lines[3], { kind: 'context', oldLine: 10, newLine: 10, text: ' line10' });
  assert.deepEqual(lines[4], { kind: 'del', oldLine: 11, newLine: null, text: '-old11' });
  assert.deepEqual(lines[5], { kind: 'add', oldLine: null, newLine: 11, text: '+new11a' });
  assert.deepEqual(lines[6], { kind: 'add', oldLine: null, newLine: 12, text: '+new11b' });
  assert.deepEqual(lines[7], { kind: 'context', oldLine: 12, newLine: 13, text: ' line12' });
  assert.deepEqual(lines[8], { kind: 'hunk', oldLine: null, newLine: null, text: '@@ -30,2 +31,2 @@' });
  assert.deepEqual(lines[9], { kind: 'del', oldLine: 30, newLine: null, text: '-foo' });
  assert.deepEqual(lines[10], { kind: 'add', oldLine: null, newLine: 31, text: '+bar' });
  assert.deepEqual(lines[11], { kind: 'meta', oldLine: null, newLine: null, text: '\\ No newline at end of file' });
});

test('treats --- and +++ lines inside a hunk as del/add rather than meta headers', () => {
  const diff = [
    '--- a/doc.md',
    '+++ b/doc.md',
    '@@ -1,2 +1,2 @@',
    '----',
    '++++',
  ].join('\n');

  const lines = parseUnifiedDiff(diff);
  assert.equal(lines[3].kind, 'del');
  assert.equal(lines[3].oldLine, 1);
  assert.equal(lines[4].kind, 'add');
  assert.equal(lines[4].newLine, 1);
});

test('handles empty input and truncation notice cleanly', () => {
  assert.deepEqual(parseUnifiedDiff(''), []);
  const lines = parseUnifiedDiff('@@ -1,1 +1,1 @@\n+hello\n... [diff truncated at 65536 bytes]');
  assert.equal(lines.length, 3);
  assert.equal(lines[2].kind, 'meta');
  assert.equal(lines[2].oldLine, null);
  assert.equal(lines[2].newLine, null);
});
