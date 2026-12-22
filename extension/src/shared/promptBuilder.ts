import type { AnimaTool } from './types.ts';

function formatCompactSignature(tool: AnimaTool): string {
  const schema = tool.inputSchema ?? {};
  const props =
    schema.properties && typeof schema.properties === 'object'
      ? (schema.properties as Record<string, { type?: string }>)
      : {};
  const required = Array.isArray(schema.required)
    ? new Set(schema.required.map(String))
    : new Set<string>();

  const args = Object.entries(props).map(([key, val]) => {
    const t = val?.type ?? 'any';
    return `${key}${required.has(key) ? '' : '?'}:${t}`;
  });

  const tag =
    tool.origin === 'forged'
      ? '[forged]'
      : tool.origin === 'upstream'
        ? `[${tool.upstream_name ?? 'upstream'}]`
        : '';

  return `- ${tool.name}(${args.join(', ')}) ${tag ? `${tag} ` : ''}- ${tool.description}`.trim();
}

export function formatCustomRulesBlock(customInstructions?: string): string {
  const trimmed = customInstructions?.trim() ?? '';
  if (!trimmed) return '';
  return `<anima_custom_rules>\n${trimmed}\n</anima_custom_rules>`;
}

export function formatCustomReminderBlock(customInstructions?: string): string {
  const trimmed = customInstructions?.trim() ?? '';
  if (!trimmed) return '';
  return [
    '<anima_reminder>',
    trimmed,
    '(Background reminder only — continue the current task and follow these rules; no need to acknowledge separately.)',
    '</anima_reminder>',
  ].join('\n');
}

export function appendPeriodicReminder(
  payloadText: string,
  customInstructions: string | undefined,
  everyNRounds: number,
  completedRounds: number,
): { text: string; reminded: boolean } {
  const reminder = formatCustomReminderBlock(customInstructions);
  if (!reminder || everyNRounds <= 0 || completedRounds <= 0) {
    return { text: payloadText, reminded: false };
  }
  if (completedRounds % everyNRounds !== 0) {
    return { text: payloadText, reminded: false };
  }
  const sep = payloadText.endsWith('\n') ? '\n' : '\n\n';
  return { text: `${payloadText}${sep}${reminder}`, reminded: true };
}

export function buildAnimaInstructions(
  tools: AnimaTool[],
  routedQuery?: string,
  customInstructions?: string,
): string {
  const header = [
    '[Anima Local MCP Tools]',
    'To call a local tool, emit one or more XML blocks wrapped in a fenced ```xml code block with a valid JSON object body (prevents Markdown from corrupting quotes or code):',
    '```xml',
    '<anima_call id="c1" name="tool_name">',
    '{"param": "value"}',
    '</anima_call>',
    '```',
    'Wait for <anima_result> before claiming tool outputs. Never fabricate tool results.',
  ];

  if (routedQuery) {
    header.push(`(Showing top ${tools.length} BM25-routed tools for current prompt.)`);
  }

  header.push('', `Available tools (${tools.length}):`);
  for (const tool of tools) {
    header.push(formatCompactSignature(tool));
  }

  const customBlock = formatCustomRulesBlock(customInstructions);
  if (customBlock) {
    header.push('', customBlock);
  }

  return header.join('\n');
}
