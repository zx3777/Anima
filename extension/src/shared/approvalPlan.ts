import { HIGH_RISK_TOOLS, type ApprovalMode, type ParsedToolCall } from './types.ts';

/**
 * Built-in tools that only read. They are already fully bounded by the daemon
 * `PathSandbox`, so an undo window buys nothing and only adds friction.
 */
export const READ_ONLY_TOOLS = new Set([
  'read_file',
  'read_files',
  'list_dir',
  'search_code',
  'find_files',
  'list_forged_tools',
  'list_snapshots',
  'diff_snapshot',
  'search_tools',
  'load_session',
  'save_session',
]);

export type ApprovalTier = 'instant' | 'countdown' | 'manual';
export type CallRisk = 'read-only' | 'write' | 'high-risk';

export interface ApprovalPolicy {
  mode: ApprovalMode;
  confirmHighRisk: boolean;
  readOnlyInstant: boolean;
  countdownMs: number;
  highRiskCountdownMs: number;
}

export interface CountdownBatch {
  calls: ParsedToolCall[];
  delayMs: number;
}

export interface ApprovalPlan {
  instant: ParsedToolCall[];
  countdown: CountdownBatch | null;
  manual: ParsedToolCall[];
}

export const MIN_COUNTDOWN_MS = 1000;
export const MAX_COUNTDOWN_MS = 60000;

/**
 * Clamps a duration into the usable range. Anything that is not a number or a
 * non-blank numeric string falls back, so clearing the settings input restores
 * the default instead of snapping to the one-second floor.
 */
export function clampCountdownMs(value: unknown, fallback: number): number {
  const ms =
    typeof value === 'number'
      ? value
      : typeof value === 'string' && value.trim() !== ''
        ? Number(value)
        : Number.NaN;
  if (!Number.isFinite(ms)) return fallback;
  return Math.min(MAX_COUNTDOWN_MS, Math.max(MIN_COUNTDOWN_MS, Math.round(ms)));
}

/**
 * Unknown tools (forged and upstream) are treated as `write`: they are not on
 * the read-only allowlist, so they get the undo window rather than skipping it.
 */
export function classifyRisk(toolName: string): CallRisk {
  if (HIGH_RISK_TOOLS.has(toolName)) return 'high-risk';
  if (READ_ONLY_TOOLS.has(toolName)) return 'read-only';
  return 'write';
}

export function approvalPolicyFromSettings(settings: {
  approvalMode: ApprovalMode;
  confirmHighRisk: boolean;
  readOnlyInstant: boolean;
  countdownMs: number;
  highRiskCountdownMs: number;
}): ApprovalPolicy {
  return {
    mode: settings.approvalMode,
    confirmHighRisk: settings.confirmHighRisk,
    readOnlyInstant: settings.readOnlyInstant,
    countdownMs: settings.countdownMs,
    highRiskCountdownMs: settings.highRiskCountdownMs,
  };
}

/** Resolves which gate a single call passes through, and how long it waits. */
export function resolveTier(
  toolName: string,
  policy: ApprovalPolicy,
): { tier: ApprovalTier; delayMs: number; risk: CallRisk } {
  const risk = classifyRisk(toolName);

  // The high-risk guard outranks the mode in every direction, so turning on
  // `countdown` or `instant` can never silently weaken it.
  if (risk === 'high-risk' && policy.confirmHighRisk) {
    return { tier: 'manual', delayMs: 0, risk };
  }
  if (policy.mode === 'manual') return { tier: 'manual', delayMs: 0, risk };
  if (policy.mode === 'instant') return { tier: 'instant', delayMs: 0, risk };

  if (risk === 'read-only' && policy.readOnlyInstant) {
    return { tier: 'instant', delayMs: 0, risk };
  }
  const delayMs =
    risk === 'high-risk'
      ? clampCountdownMs(policy.highRiskCountdownMs, 10000)
      : clampCountdownMs(policy.countdownMs, 3000);
  return { tier: 'countdown', delayMs, risk };
}

/**
 * Splits newly detected calls into the three gates. Everything that waits goes
 * into a single countdown batch holding the longest delay any member asked for,
 * so one assistant turn still produces one execution and one `<anima_result>`.
 */
export function resolveApprovalPlan(
  calls: ParsedToolCall[],
  policy: ApprovalPolicy,
): ApprovalPlan {
  const instant: ParsedToolCall[] = [];
  const countdownCalls: ParsedToolCall[] = [];
  const manual: ParsedToolCall[] = [];
  let delayMs = 0;

  for (const call of calls) {
    const resolved = resolveTier(call.name, policy);
    if (resolved.tier === 'instant') {
      instant.push(call);
    } else if (resolved.tier === 'manual') {
      manual.push(call);
    } else {
      countdownCalls.push(call);
      delayMs = Math.max(delayMs, resolved.delayMs);
    }
  }

  return {
    instant,
    countdown: countdownCalls.length > 0 ? { calls: countdownCalls, delayMs } : null,
    manual,
  };
}

export type CountdownStep =
  | { action: 'hold'; remainingMs: number }
  | { action: 'tick'; remainingMs: number }
  | { action: 'fire'; remainingMs: 0 };

/**
 * One step of the auto-run clock.
 *
 * A hidden tab holds the clock instead of advancing it: Chrome throttles
 * background timers, and more importantly an undo window nobody can see is not
 * an undo window at all. Backwards clock skew is floored at zero so a system
 * time change cannot fire the batch early.
 */
export function advanceCountdown(
  remainingMs: number,
  elapsedMs: number,
  hidden: boolean,
): CountdownStep {
  if (hidden) return { action: 'hold', remainingMs };
  const next = remainingMs - Math.max(0, elapsedMs);
  return next > 0 ? { action: 'tick', remainingMs: next } : { action: 'fire', remainingMs: 0 };
}

/** Short human label for the countdown banner, e.g. `exec_command` or `3 tool calls`. */
export function describeCountdownBatch(calls: ParsedToolCall[]): string {
  if (calls.length === 1) return calls[0]!.name;
  const unique = [...new Set(calls.map(c => c.name))];
  if (unique.length === 1) return `${calls.length} × ${unique[0]}`;
  return `${calls.length} tool calls`;
}

export function highRiskNames(calls: ParsedToolCall[]): string[] {
  return [...new Set(calls.filter(c => HIGH_RISK_TOOLS.has(c.name)).map(c => c.name))];
}
