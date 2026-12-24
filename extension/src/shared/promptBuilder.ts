import type { AnimaTool, ProjectContextResponse, ProjectRuleEntry, SessionStatusInfo } from './types.ts';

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

export const DEFER_UPSTREAM_THRESHOLD = 15;

export function formatProjectRulesBlock(rules?: ProjectRuleEntry[]): string {
  if (!rules || rules.length === 0) return '';
  const parts: string[] = ['<anima_project_rules>'];
  for (const r of rules) {
    const body = r.content?.trim() ?? '';
    if (!body) continue;
    const suffix = r.truncated ? ' (truncated at 16 KB; use read_file for full text)' : '';
    parts.push(`### ${r.name}${suffix}`, body, '');
  }
  if (parts.length === 1) return '';
  parts[parts.length - 1] = '</anima_project_rules>';
  return parts.join('\n');
}

export function formatSessionHintLine(session?: SessionStatusInfo | null): string {
  if (!session?.has_summary) return '';
  const meta: string[] = [];
  if (session.summary_updated_at) meta.push(session.summary_updated_at);
  if (session.summary_title) meta.push(`"${session.summary_title}"`);
  const detail = meta.length > 0 ? ` (${meta.join(' | ')})` : '';
  return `Saved session summary available${detail}: call load_session() to resume prior work if requested.`;
}

export interface BuildInstructionsOptions {
  deferLargeUpstreams?: boolean;
  deferThreshold?: number;
  projectContext?: ProjectContextResponse | null;
}

export function buildAnimaInstructions(
  tools: AnimaTool[],
  routedQuery?: string,
  customInstructions?: string,
  options?: BuildInstructionsOptions,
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

  const hasSearchTools = tools.some(t => t.name === 'search_tools');
  const deferLarge = Boolean(options?.deferLargeUpstreams) && hasSearchTools;
  const threshold = options?.deferThreshold ?? DEFER_UPSTREAM_THRESHOLD;

  const upstreamCounts = new Map<string, number>();
  if (deferLarge) {
    for (const tool of tools) {
      if (tool.origin === 'upstream') {
        const up = tool.upstream_name ?? 'upstream';
        upstreamCounts.set(up, (upstreamCounts.get(up) ?? 0) + 1);
      }
    }
  }

  const deferredUpstreams = new Map<string, number>();
  const inlineTools: AnimaTool[] = [];
  for (const tool of tools) {
    if (deferLarge && tool.origin === 'upstream') {
      const up = tool.upstream_name ?? 'upstream';
      const count = upstreamCounts.get(up) ?? 0;
      if (count > threshold) {
        deferredUpstreams.set(up, count);
        continue;
      }
    }
    inlineTools.push(tool);
  }

  if (routedQuery) {
    header.push(`(Showing top ${inlineTools.length} BM25-routed tools for current prompt.)`);
  }

  header.push('', `Available tools (${inlineTools.length}):`);
  for (const tool of inlineTools) {
    header.push(formatCompactSignature(tool));
  }

  if (deferredUpstreams.size > 0) {
    header.push(
      '',
      'Deferred upstream MCP servers (call search_tools to inspect full JSON schemas before calling):',
    );
    for (const [up, count] of deferredUpstreams) {
      header.push(
        `- ${up} (${count} tools): call search_tools with {"upstream": "${up}", "query": "..."} or {"names": ["${up}.<tool>", ...]}`,
      );
    }
  }

  const projectRulesBlock = formatProjectRulesBlock(options?.projectContext?.rules);
  if (projectRulesBlock) {
    header.push('', projectRulesBlock);
  }

  const sessionHint = formatSessionHintLine(options?.projectContext?.session);
  if (sessionHint) {
    header.push('', sessionHint);
  }

  const customBlock = formatCustomRulesBlock(customInstructions);
  if (customBlock) {
    header.push('', customBlock);
  }

  return header.join('\n');
}
