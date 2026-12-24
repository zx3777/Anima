import assert from 'node:assert/strict';
import { test } from 'node:test';
import { appendPeriodicReminder, buildAnimaInstructions, formatCustomRulesBlock } from '../src/shared/promptBuilder.ts';
import type { AnimaTool } from '../src/shared/types.ts';

test('builds compact instructions with origin tags and optional markers', () => {
  const tools: AnimaTool[] = [
    {
      name: 'read_file',
      description: 'Read UTF-8 file',
      origin: 'builtin',
      inputSchema: {
        type: 'object',
        properties: { path: { type: 'string' }, start_line: { type: 'integer' } },
        required: ['path'],
      },
    },
    {
      name: 'word_count',
      description: 'Count words',
      origin: 'forged',
      runtime: 'python3',
      inputSchema: {
        type: 'object',
        properties: { text: { type: 'string' } },
        required: ['text'],
      },
    },
    {
      name: 'github.get_issue',
      description: 'Fetch issue',
      origin: 'upstream',
      upstream_name: 'github',
      inputSchema: { type: 'object', properties: { id: { type: 'integer' } }, required: ['id'] },
    },
  ];

  const text = buildAnimaInstructions(tools, 'count words in file');
  assert.match(text, /```xml\n<anima_call id="c1" name="tool_name">/);
  assert.match(text, /<\/anima_call>\n```/);
  assert.match(text, /Showing top 3 BM25-routed tools/);
  assert.match(text, /read_file\(path:string, start_line\?:integer\)/);
  assert.match(text, /word_count\(text:string\) \[forged\]/);
  assert.match(text, /github\.get_issue\(id:integer\) \[github\]/);
});

test('omits custom rule tags when customInstructions is empty or whitespace', () => {
  const textEmpty = buildAnimaInstructions([], undefined, '');
  const textSpaces = buildAnimaInstructions([], undefined, '   \n\t  ');
  assert.doesNotMatch(textEmpty, /<anima_custom_rules>/);
  assert.doesNotMatch(textSpaces, /<anima_custom_rules>/);
  assert.equal(formatCustomRulesBlock('   '), '');

  const noRem = appendPeriodicReminder('<anima_result/>', '   ', 2, 2);
  assert.equal(noRem.reminded, false);
  assert.equal(noRem.text, '<anima_result/>');
});

test('appends custom rules on initial insert and periodic reminder every N rounds', () => {
  const initial = buildAnimaInstructions([], undefined, '# Rule 1: Do not pip install');
  assert.match(initial, /<anima_custom_rules>\n# Rule 1: Do not pip install\n<\/anima_custom_rules>/);

  const r1 = appendPeriodicReminder('<anima_result/>', '# Rule 1', 3, 1);
  assert.equal(r1.reminded, false);
  assert.equal(r1.text, '<anima_result/>');

  const r3 = appendPeriodicReminder('<anima_result/>', '# Rule 1', 3, 3);
  assert.equal(r3.reminded, true);
  assert.match(r3.text, /<anima_reminder>\n# Rule 1\n/);
  assert.match(r3.text, /<\/anima_reminder>$/);

  const disabled = appendPeriodicReminder('<anima_result/>', '# Rule 1', 0, 3);
  assert.equal(disabled.reminded, false);
});

test('defers large upstream MCP servers while keeping builtin and small upstreams inline', () => {
  const tools: AnimaTool[] = [
    { name: 'read_file', description: 'Read file', origin: 'builtin', inputSchema: { type: 'object' } },
    { name: 'search_tools', description: 'Search tools', origin: 'builtin', inputSchema: { type: 'object' } },
    { name: 'mini.ping', description: 'Ping', origin: 'upstream', upstream_name: 'mini', inputSchema: { type: 'object' } },
  ];
  for (let i = 0; i < 20; i += 1) {
    tools.push({
      name: `rea.tool_${i}`,
      description: `REA tool ${i}`,
      origin: 'upstream',
      upstream_name: 'rea',
      inputSchema: { type: 'object' },
    });
  }

  const text = buildAnimaInstructions(tools, undefined, undefined, { deferLargeUpstreams: true });
  assert.match(text, /Available tools \(3\):/);
  assert.match(text, /read_file\(\)/);
  assert.match(text, /search_tools\(\)/);
  assert.match(text, /mini\.ping\(\)/);
  assert.doesNotMatch(text, /rea\.tool_0\(\)/);
  assert.match(text, /Deferred upstream MCP servers/);
  assert.match(text, /- rea \(20 tools\): call search_tools/);
});

test('buildAnimaInstructions appends matched project rules and 1-line session summary hint', () => {
  const tools = [
    {
      name: 'read_file',
      description: 'Read file',
      origin: 'builtin' as const,
      inputSchema: { type: 'object' },
    },
    {
      name: 'load_session',
      description: 'Load session',
      origin: 'builtin' as const,
      inputSchema: { type: 'object' },
    },
  ];
  const text = buildAnimaInstructions(tools, undefined, 'My custom rule', {
    projectContext: {
      ok: true,
      root: '/repo',
      rules: [
        { name: 'agents.md', content: 'Always run tests.', truncated: false },
        { name: 'GEMINI.md', content: 'Keep diffs small.', truncated: true },
      ],
      session: {
        has_summary: true,
        summary_title: 'Auth refactor',
        summary_updated_at: '2026-12-24 16:00 UTC',
        has_progress: false,
        progress_count: 0,
      },
    },
  });
  assert.match(text, /<anima_project_rules>/);
  assert.match(text, /### agents\.md/);
  assert.match(text, /Always run tests\./);
  assert.match(text, /### GEMINI\.md \(truncated at 16 KB; use read_file for full text\)/);
  assert.match(
    text,
    /Saved session summary available \(2026-12-24 16:00 UTC \| "Auth refactor"\): call load_session\(\)/,
  );
  assert.match(text, /<anima_custom_rules>/);
});
