import { clampCountdownMs } from './approvalPlan.ts';
import { LOCALES, type LanguagePreference } from './i18n.ts';
import {
  DEFAULT_BRIDGE_SETTINGS,
  PROJECT_RULE_FILE_OPTIONS,
  type ApprovalMode,
  type BridgeSettings,
  type ThemePreference,
} from './types.ts';

const APPROVAL_MODES: ApprovalMode[] = ['manual', 'countdown', 'instant'];
const THEME_PREFERENCES: ThemePreference[] = ['light', 'dark', 'auto'];

function isThemePreference(value: unknown): value is ThemePreference {
  return typeof value === 'string' && (THEME_PREFERENCES as string[]).includes(value);
}

export function resolveEffectiveTheme(
  pref: ThemePreference,
  systemPrefersDark = false,
): 'light' | 'dark' {
  if (pref === 'light' || pref === 'dark') return pref;
  return systemPrefersDark ? 'dark' : 'light';
}

function isApprovalMode(value: unknown): value is ApprovalMode {
  return typeof value === 'string' && (APPROVAL_MODES as string[]).includes(value);
}

/**
 * Normalizes any stored settings blob into a complete `BridgeSettings`.
 *
 * Settings persisted before `approvalMode` existed only carry the legacy
 * `autoExecute` boolean, so the mode is derived from it and an upgrade keeps
 * behaving exactly as it did. The mirror is written back as
 * `autoExecute = mode === 'instant'`, which makes a downgrade fail safe:
 * an older build reading a `countdown` profile falls back to manual approval
 * rather than to unconfirmed execution.
 *
 * Idempotent: feeding the result back in is a no-op.
 */
export function migrateBridgeSettings(raw: unknown): BridgeSettings {
  const stored = (raw && typeof raw === 'object' ? raw : {}) as Partial<BridgeSettings>;
  const merged: BridgeSettings = { ...DEFAULT_BRIDGE_SETTINGS, ...stored };

  const mode: ApprovalMode = isApprovalMode(stored.approvalMode)
    ? stored.approvalMode
    : merged.autoExecute
      ? 'instant'
      : 'manual';

  return {
    ...merged,
    approvalMode: mode,
    autoExecute: mode === 'instant',
    countdownMs: clampCountdownMs(merged.countdownMs, DEFAULT_BRIDGE_SETTINGS.countdownMs),
    highRiskCountdownMs: clampCountdownMs(
      merged.highRiskCountdownMs,
      DEFAULT_BRIDGE_SETTINGS.highRiskCountdownMs,
    ),
    deferLargeUpstreams:
      typeof merged.deferLargeUpstreams === 'boolean'
        ? merged.deferLargeUpstreams
        : DEFAULT_BRIDGE_SETTINGS.deferLargeUpstreams,
    enableProjectRules:
      typeof merged.enableProjectRules === 'boolean'
        ? merged.enableProjectRules
        : DEFAULT_BRIDGE_SETTINGS.enableProjectRules,
    projectRuleFiles: normalizeProjectRuleFiles(merged.projectRuleFiles),
    readOnlyInstant:
      typeof merged.readOnlyInstant === 'boolean'
        ? merged.readOnlyInstant
        : DEFAULT_BRIDGE_SETTINGS.readOnlyInstant,
    language: isLanguagePreference(merged.language)
      ? merged.language
      : DEFAULT_BRIDGE_SETTINGS.language,
    theme: isThemePreference(merged.theme)
      ? merged.theme
      : DEFAULT_BRIDGE_SETTINGS.theme,
    maxAutoRounds: clampMaxAutoRounds(merged.maxAutoRounds),
    customInstructions:
      typeof merged.customInstructions === 'string'
        ? merged.customInstructions
        : DEFAULT_BRIDGE_SETTINGS.customInstructions,
    customInstructionsEveryNRounds: clampCustomReminderRounds(
      merged.customInstructionsEveryNRounds,
    ),
  };
}

function isLanguagePreference(value: unknown): value is LanguagePreference {
  return (
    typeof value === 'string' && (value === 'auto' || (LOCALES as readonly string[]).includes(value))
  );
}

/**
 * Normalizes the automation brake.
 *
 * `0` is meaningful — it disables the brake — so only a negative, fractional,
 * or non-numeric value falls back to the default. The upper bound keeps a typo
 * from turning the brake into no brake at all.
 */
export function clampMaxAutoRounds(value: unknown): number {
  const n = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(n) || n < 0) return DEFAULT_BRIDGE_SETTINGS.maxAutoRounds;
  return Math.min(Math.floor(n), 1000);
}

/**
 * Normalizes the periodic custom-instructions reminder interval.
 * `0` disables periodic re-injection (initial Insert Tools only).
 */
export function clampCustomReminderRounds(value: unknown): number {
  const n = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(n) || n < 0) {
    return DEFAULT_BRIDGE_SETTINGS.customInstructionsEveryNRounds;
  }
  return Math.min(Math.floor(n), 100);
}

export function normalizeProjectRuleFiles(value: unknown): string[] {
  if (!Array.isArray(value)) return [...DEFAULT_BRIDGE_SETTINGS.projectRuleFiles];
  const allowed = new Map<string, string>(
    PROJECT_RULE_FILE_OPTIONS.map(name => [name.toLowerCase(), name]),
  );
  const out: string[] = [];
  for (const item of value) {
    if (typeof item !== 'string') continue;
    const canon = allowed.get(item.trim().toLowerCase());
    if (canon && !out.includes(canon)) {
      out.push(canon);
    }
  }
  return out;
}
