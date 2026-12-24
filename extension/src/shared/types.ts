import type { LanguagePreference } from './i18n.ts';

export type ToolOrigin = 'builtin' | 'forged' | 'upstream';

export type TransportType = 'websocket' | 'sse';

export type ThemePreference = 'light' | 'dark' | 'auto';

export type ConnectionStatus = 'disconnected' | 'connecting' | 'connected' | 'error';

export interface AnimaTool {
  name: string;
  description: string;
  inputSchema: Record<string, unknown>;
  origin: ToolOrigin;
  runtime?: string;
  upstream_name?: string;
  entrypoint?: string;
  code?: string;
  score?: number;
  pinned?: boolean;
}

export interface ToolCounts {
  total: number;
  builtin: number;
  forged: number;
  upstream: number;
}

/**
 * How detected `<anima_call>` blocks reach execution:
 * - `manual`    every call waits for an explicit click
 * - `countdown` calls auto-run after a cancellable delay (the undo window)
 * - `instant`   calls run the moment they are detected, with no undo
 */
export type ApprovalMode = 'manual' | 'countdown' | 'instant';

export interface BridgeSettings {
  transport: TransportType;
  serverUrl: string;
  authToken: string;
  /**
   * Legacy mirror of `approvalMode` kept so settings written by this build stay
   * readable by older builds (and vice versa). `approvalMode` is the source of
   * truth; see `migrateBridgeSettings`.
   */
  autoExecute: boolean;
  autoInsert: boolean;
  autoSend: boolean;
  confirmHighRisk: boolean;
  approvalMode: ApprovalMode;
  countdownMs: number;
  highRiskCountdownMs: number;
  readOnlyInstant: boolean;
  bm25Routing: boolean;
  bm25TopK: number;
  deferLargeUpstreams: boolean;
  enableProjectRules: boolean;
  projectRuleFiles: string[];
  autoAttachLargeResults: boolean;
  largeResultThreshold: number;
  showInlineChip: boolean;
  /** UI language; `auto` follows the browser. */
  language: LanguagePreference;
  /** UI color theme; defaults to `light`. */
  theme: ThemePreference;
  /**
   * How many consecutive rounds may run without a human before automation
   * pauses itself. `0` removes the brake entirely.
   */
  maxAutoRounds: number;
  /** Optional user-authored custom instructions/rules appended to prompts. */
  customInstructions: string;
  /** Re-append customInstructions every N tool-result rounds (`0` = initial insert only). */
  customInstructionsEveryNRounds: number;
}

export const DEFAULT_BRIDGE_SETTINGS: BridgeSettings = {
  transport: 'websocket',
  serverUrl: 'ws://127.0.0.1:3006/ws',
  authToken: '',
  autoExecute: false,
  autoInsert: true,
  autoSend: false,
  confirmHighRisk: true,
  approvalMode: 'manual',
  countdownMs: 3000,
  highRiskCountdownMs: 10000,
  readOnlyInstant: true,
  bm25Routing: false,
  bm25TopK: 15,
  deferLargeUpstreams: true,
  enableProjectRules: true,
  projectRuleFiles: ['AGENTS.md'],
  autoAttachLargeResults: true,
  largeResultThreshold: 12000,
  showInlineChip: true,
  language: 'auto',
  theme: 'light',
  maxAutoRounds: 25,
  customInstructions: '',
  customInstructionsEveryNRounds: 0,
};

export const PROJECT_RULE_FILE_OPTIONS = [
  'AGENTS.md',
  'GEMINI.md',
  'CLAUDE.md',
  'RULE.md',
  'SKILL.md',
] as const;

export interface ProjectRuleEntry {
  name: string;
  content: string;
  truncated?: boolean;
}

export interface SessionStatusInfo {
  has_summary: boolean;
  summary_title?: string | null;
  summary_updated_at?: string | null;
  has_progress: boolean;
  progress_count: number;
}

export interface ProjectContextResponse {
  ok: boolean;
  root?: string;
  rules?: ProjectRuleEntry[];
  session?: SessionStatusInfo;
  error?: string;
}

export const HIGH_RISK_TOOLS = new Set([
  'exec_command',
  'delete_file',
  'forge_tool',
  'unforge_tool',
]);

export type GrantAction =
  | { kind: 'add_root'; path: string }
  | {
      kind: 'mount_upstream';
      name: string;
      command: string;
      args: string[];
      env: Record<string, string>;
      timeout_ms?: number;
    }
  | { kind: 'unmount_upstream'; name: string }
  | {
      kind: 'forge_tool';
      name: string;
      description: string;
      runtime: string;
      input_schema: Record<string, unknown>;
      code: string;
      timeout_ms?: number;
    };

export interface PendingGrant {
  id: string;
  created_at_epoch_ms: number;
  expires_at_epoch_ms: number;
  reason: string;
  action: GrantAction;
  status: 'pending' | 'approved' | 'denied' | 'expired';
}

export interface GrantApprovalResult {
  ok: boolean;
  grant?: PendingGrant;
  added_root?: string;
  activated_tools?: Array<{
    name: string;
    description: string;
    inputSchema: Record<string, unknown>;
  }>;
  message?: string;
  error?: string;
}

export interface AuditEntry {
  timestamp_ms: number;
  event: string;
  target: string;
  origin?: string;
  duration_ms?: number;
  is_error?: boolean;
  detail?: string;
}

export interface ParsedToolCall {
  id: string;
  name: string;
  arguments: Record<string, unknown>;
  rawBlock: string;
  parseError?: string;
}

export interface CallExecutionRecord {
  uid: string;
  id: string;
  name: string;
  arguments: Record<string, unknown>;
  status: 'awaiting_approval' | 'counting_down' | 'running' | 'success' | 'error' | 'denied';
  resultText?: string;
  isError?: boolean;
  durationMs?: number;
  timestamp: number;
}

export interface SnapshotRecord {
  id: string;
  timestamp_ms: number;
  tool: string;
  path: string;
  from_path?: string;
  existed: boolean;
  dest_existed?: boolean;
  added_lines: number;
  removed_lines: number;
  bytes_before: number;
  bytes_after: number;
  restorable: boolean;
  skipped_reason?: string;
  restored_from?: string;
  stored_bytes?: number;
  turn_id?: string;
  turn_round?: number;
  turn_summary?: string;
}

export interface SnapshotTurnMeta {
  turn_id: string;
  turn_round?: number;
}

export interface SnapshotDiffResponse {
  ok: boolean;
  record?: SnapshotRecord;
  mode?: 'change' | 'current';
  diff?: string;
  truncated?: boolean;
  available?: boolean;
  note?: string;
  error?: string;
}

export interface SnapshotRestoreResponse {
  ok: boolean;
  restored_id?: string;
  backup_snapshot_id?: string;
  path?: string;
  from_path?: string;
  message?: string;
  error?: string;
}

export interface SnapshotTurnRestoreResponse {
  ok: boolean;
  turn_id?: string;
  restored_count?: number;
  skipped_count?: number;
  errors?: string[];
  message?: string;
  error?: string;
}

export interface DaemonSnapshot {
  status: ConnectionStatus;
  error?: string;
  serverUrl: string;
  transport: TransportType;
  tools: AnimaTool[];
  counts: ToolCounts;
  hotLoadedNames: string[];
  pendingGrants: PendingGrant[];
  /** Daemon version from the MCP handshake; absent until one has completed. */
  daemonVersion?: string;
}

export type RuntimeRequest =
  | { type: 'ANIMA_GET_STATE' }
  | { type: 'ANIMA_RECONNECT'; settings?: Partial<BridgeSettings> }
  | { type: 'ANIMA_DISCONNECT' }
  | { type: 'ANIMA_REFRESH_TOOLS' }
  | { type: 'ANIMA_CALL_TOOL'; name: string; arguments: Record<string, unknown>; turn?: SnapshotTurnMeta }
  | { type: 'ANIMA_ROUTE_TOOLS'; query: string; topK: number; alwaysInclude: string[] }
  | { type: 'ANIMA_GET_SETTINGS' }
  | { type: 'ANIMA_SAVE_SETTINGS'; settings: Partial<BridgeSettings> }
  | { type: 'ANIMA_APPROVE_GRANT'; id: string }
  | { type: 'ANIMA_DENY_GRANT'; id: string }
  | { type: 'ANIMA_GET_AUDIT'; limit?: number }
  | { type: 'ANIMA_LIST_SNAPSHOTS'; limit?: number; path?: string }
  | { type: 'ANIMA_GET_SNAPSHOT_DIFF'; id: string; mode?: 'change' | 'current' }
  | { type: 'ANIMA_RESTORE_SNAPSHOT'; id: string }
  | { type: 'ANIMA_RESTORE_TURN'; turnId: string }
  | { type: 'ANIMA_SET_TURN_SUMMARY'; turnId: string; summary: string }
  | { type: 'ANIMA_CLEAR_SNAPSHOTS' }
  | { type: 'ANIMA_GET_SNAPSHOT_CONFIG' }
  | { type: 'ANIMA_GET_PROJECT_CONTEXT'; files?: string[]; sessionId?: string }
  | {
      type: 'ANIMA_UPDATE_SNAPSHOT_CONFIG';
      enabled?: boolean;
      snapshot_exec_command?: boolean;
    };

export type RuntimeBroadcast =
  | { type: 'ANIMA_STATE_UPDATED'; snapshot: DaemonSnapshot }
  | { type: 'ANIMA_SETTINGS_UPDATED'; settings: BridgeSettings };
