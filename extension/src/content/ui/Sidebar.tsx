import type React from 'react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  executeBatchCalls,
  formatAuthorizedCapabilityResult,
  isComposerEffectivelyEmpty,
  prepareResultDelivery,
  shouldAutoSendAfterInsert,
} from '../../shared/batchExecutor.ts';
import { parseUnifiedDiff } from '../../shared/diffParser.ts';
import { extractTurnSummary, formatSummaryPreview, groupSnapshotsByTurn } from '../../shared/snapshotGroups.ts';
import {
  advanceCountdown,
  approvalPolicyFromSettings,
  clampCountdownMs,
  describeCountdownBatch,
  highRiskNames,
  MAX_COUNTDOWN_MS,
  MIN_COUNTDOWN_MS,
  resolveTier,
} from '../../shared/approvalPlan.ts';
import {
  formatParseErrorFeedback,
  formatToolResultBlock,
  parseAnimaCalls,
} from '../../shared/callParser.ts';
import {
  appendPeriodicReminder,
  buildAnimaInstructions,
  formatCustomRulesBlock,
} from '../../shared/promptBuilder.ts';
import { resolveCurrentChatSessionId } from '../../shared/sessionId.ts';
import { resolveToolEnablement } from '../../shared/toolEnablement.ts';
import {
  DEFAULT_BRIDGE_SETTINGS,
  HIGH_RISK_TOOLS,
  PROJECT_RULE_FILE_OPTIONS,
  type AnimaTool,
  type ApprovalMode,
  type AuditEntry,
  type BridgeSettings,
  type CallExecutionRecord,
  type DaemonSnapshot,
  type GrantApprovalResult,
  type ParsedToolCall,
  type PendingGrant,
  type ProjectContextResponse,
  type RuntimeBroadcast,
  type RuntimeRequest,
  type SnapshotDiffResponse,
  type SnapshotRecord,
  type SnapshotRestoreResponse,
  type SnapshotTurnRestoreResponse,
  type ThemePreference,
} from '../../shared/types.ts';
import {
  canAutoRun,
  initialAutoRoundState,
  isBrakeEnabled,
  registerAutoRound,
  resetAutoRounds,
  type AutoRoundState,
} from '../../shared/autoRounds.ts';
import {
  createTranslator,
  effectiveLocale,
  LANGUAGE_OPTIONS,
  type LanguagePreference,
} from '../../shared/i18n.ts';
import {
  clampMaxAutoRounds,
  migrateBridgeSettings,
  resolveEffectiveTheme,
} from '../../shared/settings.ts';
import { bridgeVersion, isVersionMismatch } from '../../shared/version.ts';
import { getConversationKey } from '../adapters/index.ts';
import type { SiteAdapter } from '../adapters/types.ts';
import { InlineChipController } from './InlineChip.ts';

const ENABLED_STORAGE_KEY = 'anima.bridge.enabledTools';
const KNOWN_STORAGE_KEY = 'anima.bridge.knownTools';

type ActiveTab = 'tools' | 'activity' | 'snapshots' | 'settings';
type SeenCalls = Map<string, 'history' | 'detected'>;

/** Clock resolution of the auto-run countdown. Also the banner's repaint rate. */
const COUNTDOWN_TICK_MS = 200;

/** Uniquely identifies each parsed call instance even when models reuse id="c1". */
interface QueuedCall {
  uid: string;
  call: ParsedToolCall;
}

/** Authoritative countdown state. Lives in a ref so ticks never re-run effects. */
interface CountdownRunState {
  calls: QueuedCall[];
  remainingMs: number;
  totalMs: number;
  conversationKey: string;
}

/** Render mirror of {@link CountdownRunState}. */
interface CountdownView {
  label: string;
  remainingMs: number;
  totalMs: number;
  riskyNames: string[];
  paused: boolean;
}

const DENY_REASON = {
  recordText: 'Denied by user in Anima Bridge',
  blockText: 'Tool execution denied by user approval gate.',
};

const CANCEL_REASON = {
  recordText: 'Cancelled during the auto-run countdown',
  blockText:
    'Tool execution cancelled by the user during the auto-run countdown. Do not retry without explicit user instruction.',
};

function sendRuntime(req: RuntimeRequest): Promise<any> {
  return chrome.runtime.sendMessage(req);
}

function callSignature(call: ParsedToolCall): string {
  return `${call.id}::${call.name}::${JSON.stringify(call.arguments)}`;
}

function AnimaMarkIcon({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 128 128" fill="none" aria-hidden="true" style={{ flexShrink: 0 }}>
      <defs>
        <linearGradient id="anima-ui-l" x1="20" y1="108" x2="66" y2="16" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#0284c7" />
          <stop offset="55%" stopColor="#06b6d4" />
          <stop offset="100%" stopColor="#38bdf8" />
        </linearGradient>
        <linearGradient id="anima-ui-r" x1="60" y1="18" x2="108" y2="108" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#4f46e5" />
          <stop offset="55%" stopColor="#7c3aed" />
          <stop offset="100%" stopColor="#a855f7" />
        </linearGradient>
      </defs>
      <path
        d="M64 16 C70 16 74 20 77 27 L107 98 C109 103 105 109 99 109 L85 109 C80 109 77 106 75 101 L55 50 C52 42 54 16 64 16 Z"
        fill="url(#anima-ui-r)"
      />
      <path
        d="M64 16 C58 16 54 20 51 27 L21 98 C19 103 23 109 29 109 L43 109 C48 109 51 106 53 101 L73 46 C76 38 73 16 64 16 Z"
        fill="url(#anima-ui-l)"
      />
      <circle cx="64" cy="73" r="6" fill="#ffffff" />
    </svg>
  );
}

function formatRelativeTime(tsMs: number): string {
  const diffSec = Math.max(0, Math.floor((Date.now() - tsMs) / 1000));
  if (diffSec < 60) return `${diffSec}s`;
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin}m`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `${diffHr}h`;
  return `${Math.floor(diffHr / 24)}d`;
}

function formatAbsoluteTime(tsMs: number): string {
  const d = new Date(tsMs);
  if (Number.isNaN(d.getTime())) return '';
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const SNAPSHOT_MUTATING_TOOLS = new Set([
  'write_file',
  'edit_file',
  'batch_edit',
  'move_file',
  'delete_file',
]);

function renderUnifiedDiffLines(diffText: string) {
  return parseUnifiedDiff(diffText).map((line, idx) => {
    const cls = line.kind === 'context' ? 'anima-diff-line' : `anima-diff-line ${line.kind}`;
    return (
      <span key={idx} className={cls}>
        <span className="anima-diff-gutter" aria-hidden="true">
          <span className="anima-diff-ln">{line.oldLine ?? ''}</span>
          <span className="anima-diff-ln">{line.newLine ?? ''}</span>
        </span>
        <span className="anima-diff-code">{line.text || ' '}</span>
      </span>
    );
  });
}

interface SidebarProps {
  adapter: SiteAdapter;
  isActive: () => boolean;
  onThemeChange?: (theme: 'light' | 'dark') => void;
}

export const Sidebar: React.FC<SidebarProps> = ({ adapter, isActive, onThemeChange }) => {
  const [open, setOpen] = useState(false);
  const [tab, setTab] = useState<ActiveTab>('tools');
  const [snapshot, setSnapshot] = useState<DaemonSnapshot>({
    status: 'disconnected',
    serverUrl: DEFAULT_BRIDGE_SETTINGS.serverUrl,
    transport: DEFAULT_BRIDGE_SETTINGS.transport,
    tools: [],
    counts: { total: 0, builtin: 0, forged: 0, upstream: 0 },
    hotLoadedNames: [],
    pendingGrants: [],
  });
  const [settings, setSettings] = useState<BridgeSettings>(DEFAULT_BRIDGE_SETTINGS);
  const [enabledTools, setEnabledTools] = useState<Set<string>>(new Set());
  const [search, setSearch] = useState('');
  const [expandedTool, setExpandedTool] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [records, setRecords] = useState<CallExecutionRecord[]>([]);
  const [pendingCalls, setPendingCalls] = useState<QueuedCall[]>([]);
  const [showAudit, setShowAudit] = useState(false);
  const [auditEntries, setAuditEntries] = useState<AuditEntry[]>([]);
  const [fileSnapshots, setFileSnapshots] = useState<SnapshotRecord[]>([]);
  const [snapFilter, setSnapFilter] = useState('');
  const [snapLoading, setSnapLoading] = useState(false);
  const [daemonSnapCfg, setDaemonSnapCfg] = useState<{
    enabled: boolean;
    snapshot_exec_command: boolean;
  } | null>(null);
  const [savingSnapCfg, setSavingSnapCfg] = useState(false);
  const [projectContext, setProjectContext] = useState<ProjectContextResponse | null>(null);
  const [chatSessionId, setChatSessionId] = useState<string>(() => resolveCurrentChatSessionId());
  const refreshProjectContextRef = useRef<() => void>(() => {});
  const [expandedSnapId, setExpandedSnapId] = useState<string | null>(null);
  const [snapDiffMode, setSnapDiffMode] = useState<'change' | 'current'>('change');
  const [snapDiffWrap, setSnapDiffWrap] = useState(true);
  const [snapVisibleGroups, setSnapVisibleGroups] = useState(20);
  const [toggledTurnKeys, setToggledTurnKeys] = useState<Record<string, boolean>>({});
  const [expandedNoteKeys, setExpandedNoteKeys] = useState<Record<string, boolean>>({});
  const [snapDiffCache, setSnapDiffCache] = useState<Record<string, SnapshotDiffResponse>>({});
  const [snapDiffLoading, setSnapDiffLoading] = useState(false);
  const [confirmRestoreId, setConfirmRestoreId] = useState<string | null>(null);
  const [restoringSnapId, setRestoringSnapId] = useState<string | null>(null);
  const [confirmRestoreTurnId, setConfirmRestoreTurnId] = useState<string | null>(null);
  const [restoringTurnId, setRestoringTurnId] = useState<string | null>(null);
  const turnRoundRef = useRef(0);
  const activeTurnRef = useRef<{ turn_id: string; turn_round?: number; hasSnapshot: boolean } | null>(null);
  const runningBatchRef = useRef(0);
  const turnAnchorMapRef = useRef<Map<string, WeakRef<Element>>>(new Map());
  const pendingEndTurnRef = useRef<{ text: string; since: number } | null>(null);
  const endTurnTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const [busyGrantId, setBusyGrantId] = useState<string | null>(null);
  const [countdown, setCountdown] = useState<CountdownView | null>(null);
  /** Render mirror of `autoRoundsRef`, so the banner and badge update. */
  const [autoRounds, setAutoRounds] = useState<AutoRoundState>(initialAutoRoundState);
  const [prefersDark, setPrefersDark] = useState<boolean>(
    () => typeof window !== 'undefined' && Boolean(window.matchMedia?.('(prefers-color-scheme: dark)').matches),
  );

  const effectiveTheme = useMemo(
    () => resolveEffectiveTheme(settings.theme, prefersDark),
    [settings.theme, prefersDark],
  );

  useEffect(() => {
    if (typeof window === 'undefined' || !window.matchMedia) return;
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = (evt: MediaQueryListEvent) => setPrefersDark(evt.matches);
    setPrefersDark(mq.matches);
    mq.addEventListener?.('change', onChange);
    return () => mq.removeEventListener?.('change', onChange);
  }, []);

  useEffect(() => {
    onThemeChange?.(effectiveTheme);
  }, [effectiveTheme, onThemeChange]);

  /**
   * Authoritative automation budget. Kept in a ref because the gate is consulted
   * inside the scan callback, which must not re-subscribe when the count moves.
   */
  const autoRoundsRef = useRef<AutoRoundState>(initialAutoRoundState());
  const pendingCallsRef = useRef<QueuedCall[]>([]);
  const callSeqRef = useRef(0);
  const nextUid = useCallback(() => `u_${++callSeqRef.current}`, []);
  const deliveryQueueRef = useRef<Promise<void>>(Promise.resolve());
  const customReminderRoundsRef = useRef(0);
  const pendingStableScanRef = useRef<{ text: string; since: number } | null>(null);
  const stableTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const scanDomCallsRef = useRef<(forceIncludeExisting?: boolean) => void>(() => {});
  const countdownRef = useRef<CountdownRunState | null>(null);
  const processedSignaturesRef = useRef<SeenCalls>(new Map());
  const processedRepliesRef = useRef(new WeakMap<Element, SeenCalls>());
  const knownToolsRef = useRef<Set<string> | null>(null);
  const settingsLoadedRef = useRef(false);
  const conversationKeyRef = useRef<string>(getConversationKey());
  const inlineChipRef = useRef<InlineChipController | null>(null);
  const insertInstructionsRef = useRef<() => void>(() => {});
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const enabledRef = useRef(enabledTools);
  enabledRef.current = enabledTools;

  const t = useMemo(
    () => createTranslator(effectiveLocale(settings.language, navigator.language)),
    [settings.language],
  );
  const tRef = useRef(t);
  tRef.current = t;

  const updatePendingCalls = useCallback(
    (updater: (prev: QueuedCall[]) => QueuedCall[]) => {
      const next = updater(pendingCallsRef.current);
      pendingCallsRef.current = next;
      setPendingCalls(next);
    },
    [],
  );

  /** Hands the budget back after any sign that a human is watching. */
  const clearAutoRoundPause = useCallback(() => {
    autoRoundsRef.current = resetAutoRounds();
    setAutoRounds(autoRoundsRef.current);
  }, []);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => {
      setToast(curr => (curr === msg ? null : curr));
    }, 3800);
  }, []);

  const getAssistantBlocks = useCallback((): { text: string; seen: SeenCalls }[] => {
    if (!adapter.getLatestAssistantMessage) {
      return adapter.getLatestAssistantTexts().map(text => ({ text, seen: processedSignaturesRef.current }));
    }
    const reply = adapter.getLatestAssistantMessage();
    if (!reply) return [];
    let seen = processedRepliesRef.current.get(reply.source);
    if (!seen) {
      seen = new Map();
      processedRepliesRef.current.set(reply.source, seen);
    }
    return [{ text: reply.text, seen }];
  }, [adapter]);

  const seedExistingHistoryCalls = useCallback(() => {
    for (const { text, seen } of getAssistantBlocks()) {
      for (const call of parseAnimaCalls(text)) {
        seen.set(call.parseError ? call.rawBlock : callSignature(call), 'history');
      }
    }
  }, [getAssistantBlocks]);

  const syncEnablementFromTools = useCallback(
    async (tools: AnimaTool[], isLiveUpdate: boolean) => {
      const names = tools.map(t => t.name);
      if (names.length === 0) return;

      const stored = await chrome.storage.local.get([ENABLED_STORAGE_KEY, KNOWN_STORAGE_KEY]);
      const storedEnabled = new Set<string>(
        Array.isArray(stored[ENABLED_STORAGE_KEY])
          ? (stored[ENABLED_STORAGE_KEY] as string[])
          : [],
      );
      const storedKnown = Array.isArray(stored[KNOWN_STORAGE_KEY])
        ? new Set<string>(stored[KNOWN_STORAGE_KEY] as string[])
        : knownToolsRef.current;

      const { enabled, known, newlyAdded } = resolveToolEnablement(
        storedEnabled.size > 0 || storedKnown !== null ? storedEnabled : enabledRef.current,
        storedKnown,
        names,
      );

      setEnabledTools(enabled);
      knownToolsRef.current = known;

      await chrome.storage.local.set({
        [ENABLED_STORAGE_KEY]: [...enabled],
        [KNOWN_STORAGE_KEY]: [...known],
      });

      if (isLiveUpdate && newlyAdded.length > 0) {
        showToast(`Hot-loaded: ${newlyAdded.join(', ')}`);
      }
    },
    [showToast],
  );

  // Initial load & broadcast listener
  useEffect(() => {
    let mounted = true;
    seedExistingHistoryCalls();

    void (async () => {
      try {
        const [stateRes, cfgRes] = await Promise.all([
          sendRuntime({ type: 'ANIMA_GET_STATE' }),
          sendRuntime({ type: 'ANIMA_GET_SETTINGS' }),
        ]);
        if (!mounted || !isActive()) return;
        if (cfgRes?.ok && cfgRes.settings) {
          settingsRef.current = cfgRes.settings;
          settingsLoadedRef.current = true;
          setSettings(cfgRes.settings);
        }
        if (stateRes?.ok && stateRes.snapshot) {
          setSnapshot(stateRes.snapshot);
          await syncEnablementFromTools(stateRes.snapshot.tools, false);
        }
      } catch {
        // Extension context reload
      }
    })();

    const listener = (msg: RuntimeBroadcast) => {
      if (!isActive()) return;
      if (msg?.type === 'ANIMA_STATE_UPDATED' && msg.snapshot) {
        setSnapshot(msg.snapshot);
        void syncEnablementFromTools(msg.snapshot.tools, true).catch(() => { isActive(); });
      } else if (msg?.type === 'ANIMA_SETTINGS_UPDATED' && msg.settings) {
        settingsRef.current = msg.settings;
        settingsLoadedRef.current = true;
        setSettings(msg.settings);
      }
    };
    chrome.runtime.onMessage.addListener(listener);

    return () => {
      mounted = false;
      try {
        chrome.runtime.onMessage.removeListener(listener);
      } catch {
        // Chrome has already removed the listener when the context was invalidated.
      }
    };
  }, [isActive, seedExistingHistoryCalls, syncEnablementFromTools]);

  const insertAndMaybeSend = useCallback(
    (
      payloadText: string,
      tag?: string,
      conversation = getConversationKey(),
      allowAutoSend = true,
    ): Promise<void> => {
      const task = deliveryQueueRef.current
        .catch(() => {})
        .then(async () => {
          const canDeliver = () =>
            isActive() && adapter.isSameConversation(conversation, getConversationKey());
          if (!canDeliver() || !settingsRef.current.autoInsert) return;

          let textToInsert = payloadText;
          let attached = false;
          const plan = prepareResultDelivery(payloadText, {
            autoAttach: settingsRef.current.autoAttachLargeResults,
            threshold: settingsRef.current.largeResultThreshold,
            tag,
          });
          if (plan.mode === 'attachment') {
            const file = new File([plan.fileContent], plan.fileName, {
              type: 'text/plain;charset=utf-8',
            });
            attached = await adapter.attachFile(file);
            if (!canDeliver()) return;
            if (attached) {
              textToInsert = plan.pointerText;
              showToast(
                `Attached ${plan.fileName} (${Math.max(1, Math.round(plan.fileContent.length / 1024))} KB)`,
              );
            }
          }

          const isNormalToolRound = tag !== 'parse-error';
          const nextRound = isNormalToolRound
            ? customReminderRoundsRef.current + 1
            : customReminderRoundsRef.current;
          if (isNormalToolRound) {
            const reminded = appendPeriodicReminder(
              textToInsert,
              settingsRef.current.customInstructions,
              settingsRef.current.customInstructionsEveryNRounds,
              nextRound,
            );
            textToInsert = reminded.text;
          }

          const before = adapter.getInputText();
          if (!(await adapter.insertText(textToInsert))) {
            showToast(tRef.current('toastInsertFailed'));
            return;
          }
          if (isNormalToolRound) {
            customReminderRoundsRef.current = nextRound;
          }
          if (!allowAutoSend || !settingsRef.current.autoSend) return;

          if (!isComposerEffectivelyEmpty(before)) {
            showToast(tRef.current('toastResultLeft'));
            return;
          }

          const canSend = () =>
            canDeliver() &&
            settingsRef.current.autoSend &&
            shouldAutoSendAfterInsert(before, adapter.getInputText(), textToInsert);
          const sent = await adapter.clickSendAsync(attached ? 10000 : 6000, canSend);
          if (!sent && canDeliver()) {
            showToast(tRef.current('toastAutoSendSkipped'));
          }
        });
      deliveryQueueRef.current = task;
      return task;
    },
    [adapter, isActive, showToast],
  );

  const runBatchAndInsert = useCallback(
    async (calls: QueuedCall[]) => {
      if (!isActive() || calls.length === 0) return;

      const convKeyAtStart = getConversationKey();
      const uidSet = new Set(calls.map(c => c.uid));
      setRecords(prev => [
        ...calls.map(q => ({
          uid: q.uid,
          id: q.call.id,
          name: q.call.name,
          arguments: q.call.arguments,
          status: 'running' as const,
          timestamp: Date.now(),
        })),
        ...prev.filter(r => !uidSet.has(r.uid)),
      ]);

      pendingEndTurnRef.current = null;
      if (endTurnTimerRef.current) {
        clearTimeout(endTurnTimerRef.current);
        endTurnTimerRef.current = null;
      }
      if (!activeTurnRef.current) {
        activeTurnRef.current = {
          turn_id: `t_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 8)}`,
          turn_round: undefined,
          hasSnapshot: false,
        };
      }
      const batchTurn = activeTurnRef.current;
      const currentReplyEl = adapter.getLatestAssistantMessage?.()?.source;
      if (currentReplyEl) {
        turnAnchorMapRef.current.set(batchTurn.turn_id, new WeakRef(currentReplyEl));
      }

      runningBatchRef.current += 1;
      let outcomes: Awaited<ReturnType<typeof executeBatchCalls>>['outcomes'];
      let combinedMessage: string;
      try {
        const execRes = await executeBatchCalls(
          calls.map(q => q.call),
          async call => {
            const isMutating = SNAPSHOT_MUTATING_TOOLS.has(call.name);
            const isExec = call.name === 'exec_command';
            if ((isMutating || isExec) && batchTurn.turn_round === undefined) {
              batchTurn.turn_round = ++turnRoundRef.current;
            }
            const turnMeta =
              batchTurn.turn_round !== undefined
                ? { turn_id: batchTurn.turn_id, turn_round: batchTurn.turn_round }
                : undefined;
            const callArgs =
              call.name === 'save_session' || call.name === 'load_session'
                ? { ...call.arguments, session_id: resolveCurrentChatSessionId() }
                : call.arguments;
            const res = await sendRuntime({
              type: 'ANIMA_CALL_TOOL',
              name: call.name,
              arguments: callArgs,
              ...(turnMeta ? { turn: turnMeta } : {}),
            });
            const text = res?.ok ? String(res.text ?? '') : String(res?.error ?? 'Execution failed');
            const isError = !res?.ok || Boolean(res?.isError);
            if (call.name === 'save_session' && !isError) {
              refreshProjectContextRef.current();
            }
            const recordedFileSnap =
              isMutating && !isError && /(?:\[snapshot:|\|\s*snapshot:)\s*[^\s\])]+/.test(text);
            const recordedExecSnap =
              isExec && /\[snapshots: \d+ file\(s\) recorded\]/.test(text);
            if (recordedFileSnap || recordedExecSnap) {
              batchTurn.hasSnapshot = true;
            }
            return {
              text,
              isError,
            };
          },
        );
        outcomes = execRes.outcomes;
        combinedMessage = execRes.combinedMessage;
      } finally {
        runningBatchRef.current = Math.max(0, runningBatchRef.current - 1);
      }

      if (!isActive() || !adapter.isSameConversation(convKeyAtStart, getConversationKey())) {
        return;
      }

      const outcomeByUid = new Map(calls.map((q, idx) => [q.uid, outcomes[idx]]));
      setRecords(prev =>
        prev.map(r => {
          const hit = outcomeByUid.get(r.uid);
          if (!hit) return r;
          return {
            ...r,
            status: hit.isError ? 'error' : 'success',
            resultText: hit.text,
            isError: hit.isError,
            durationMs: hit.durationMs,
          };
        }),
      );

      await insertAndMaybeSend(combinedMessage, calls[0]?.call.name ?? 'batch', convKeyAtStart);
    },
    [adapter, insertAndMaybeSend, isActive],
  );

  /**
   * Rejects a batch and tells the model once, so a denied or cancelled call is
   * never silently dropped (which would make the model retry it verbatim).
   */
  const rejectCalls = useCallback(
    (calls: QueuedCall[], reason: { recordText: string; blockText: string }) => {
      if (calls.length === 0) return;
      const uids = new Set(calls.map(c => c.uid));
      updatePendingCalls(prev => prev.filter(c => !uids.has(c.uid)));
      setRecords(prev =>
        prev.map(r =>
          uids.has(r.uid)
            ? { ...r, status: 'denied' as const, resultText: reason.recordText, isError: true }
            : r,
        ),
      );
      const block = calls
        .map(q => formatToolResultBlock(q.call.id, q.call.name, reason.blockText, true))
        .join('\n\n');
      void insertAndMaybeSend(block, calls[0]?.call.name);
    },
    [insertAndMaybeSend, updatePendingCalls],
  );

  /** Drops the countdown without notifying the model (conversation left / context gone). */
  const clearCountdown = useCallback(() => {
    countdownRef.current = null;
    inlineChipRef.current?.setCountdown(null);
    setCountdown(null);
  }, []);

  const takeCountdown = useCallback((): QueuedCall[] => {
    const state = countdownRef.current;
    clearCountdown();
    return state?.calls ?? [];
  }, [clearCountdown]);

  const cancelCountdown = useCallback(() => {
    rejectCalls(takeCountdown(), CANCEL_REASON);
  }, [rejectCalls, takeCountdown]);

  const runCountdownNow = useCallback(() => {
    const calls = takeCountdown();
    if (calls.length > 0) void runBatchAndInsert(calls);
  }, [runBatchAndInsert, takeCountdown]);

  const publishCountdown = useCallback((state: CountdownRunState) => {
    const parsedCalls = state.calls.map(q => q.call);
    inlineChipRef.current?.setCountdown(Math.max(0, state.remainingMs / 1000));
    setCountdown({
      label: describeCountdownBatch(parsedCalls),
      remainingMs: state.remainingMs,
      totalMs: state.totalMs,
      riskyNames: highRiskNames(parsedCalls),
      paused: document.hidden,
    });
  }, []);

  /**
   * Opens (or extends) the undo window. Calls detected while one is already
   * running join that batch, so a single assistant turn still executes once and
   * produces a single `<anima_result>`.
   */
  const startCountdown = useCallback(
    (calls: QueuedCall[], delayMs: number) => {
      const existing = countdownRef.current;
      const next: CountdownRunState = {
        calls: existing ? [...existing.calls, ...calls] : calls,
        remainingMs: Math.max(existing?.remainingMs ?? 0, delayMs),
        totalMs: Math.max(existing?.totalMs ?? 0, delayMs),
        conversationKey: existing?.conversationKey ?? getConversationKey(),
      };
      countdownRef.current = next;
      const uidSet = new Set(calls.map(c => c.uid));
      setRecords(prev => [
        ...calls.map(q => ({
          uid: q.uid,
          id: q.call.id,
          name: q.call.name,
          arguments: q.call.arguments,
          status: 'counting_down' as const,
          timestamp: Date.now(),
        })),
        ...prev.filter(r => !uidSet.has(r.uid)),
      ]);
      publishCountdown(next);
    },
    [publishCountdown],
  );

  const countdownActive = countdown !== null;

  useEffect(() => {
    if (!countdownActive) return;
    let lastTick = Date.now();

    // Chrome throttles background intervals to roughly once a minute, so the
    // first tick after returning to the tab would otherwise bill the whole
    // hidden stretch against the clock and drain it instantly. Restart the
    // measurement at the moment the tab becomes visible again.
    const onVisibility = () => {
      lastTick = Date.now();
      if (!document.hidden) {
        setCountdown(v => (v?.paused ? { ...v, paused: false } : v));
      }
    };
    document.addEventListener('visibilitychange', onVisibility);

    const id = setInterval(() => {
      const now = Date.now();
      const elapsed = now - lastTick;
      lastTick = now;

      const state = countdownRef.current;
      if (!state) return;

      if (!isActive()) {
        clearCountdown();
        return;
      }

      const step = advanceCountdown(state.remainingMs, elapsed, document.hidden);
      if (step.action === 'hold') {
        setCountdown(v => (v && !v.paused ? { ...v, paused: true } : v));
        return;
      }

      // Leaving the conversation mid-countdown must not fire into the new one.
      if (!adapter.isSameConversation(state.conversationKey, getConversationKey())) {
        clearCountdown();
        return;
      }

      state.remainingMs = step.remainingMs;
      if (step.action === 'tick') {
        publishCountdown(state);
        return;
      }

      const batch = state.calls;
      clearCountdown();
      void runBatchAndInsert(batch);
    }, COUNTDOWN_TICK_MS);

    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      clearInterval(id);
    };
  }, [adapter, clearCountdown, countdownActive, isActive, publishCountdown, runBatchAndInsert]);

  // Never leave a timer or a chip badge behind when the mount goes away.
  useEffect(() => {
    return () => {
      clearCountdown();
      if (stableTimerRef.current) {
        clearTimeout(stableTimerRef.current);
        stableTimerRef.current = null;
      }
    };
  }, [clearCountdown]);

  const persistSettings = useCallback((patch: Partial<BridgeSettings>): BridgeSettings => {
    const next = migrateBridgeSettings({ ...settingsRef.current, ...patch });
    settingsRef.current = next;
    setSettings(next);
    void sendRuntime({ type: 'ANIMA_SAVE_SETTINGS', settings: next });
    return next;
  }, []);

  const flushPendingCallsWithPolicy = useCallback(
    (nextSettings: BridgeSettings) => {
      const queued = pendingCallsRef.current;
      if (queued.length === 0) return;

      const limit = nextSettings.maxAutoRounds;
      if (!canAutoRun(autoRoundsRef.current, limit)) return;

      const policy = approvalPolicyFromSettings(nextSettings);
      const instantQueued: QueuedCall[] = [];
      const countdownQueued: QueuedCall[] = [];
      const remainingManual: QueuedCall[] = [];
      let delayMs = 0;

      for (const q of queued) {
        const resolved = resolveTier(q.call.name, policy);
        if (resolved.tier === 'instant') {
          instantQueued.push(q);
        } else if (resolved.tier === 'countdown') {
          countdownQueued.push(q);
          delayMs = Math.max(delayMs, resolved.delayMs);
        } else {
          remainingManual.push(q);
        }
      }

      if (instantQueued.length === 0 && countdownQueued.length === 0) return;

      updatePendingCalls(() => remainingManual);

      const { state, justPaused } = registerAutoRound(autoRoundsRef.current, limit);
      autoRoundsRef.current = state;
      setAutoRounds(state);
      if (justPaused) {
        showToast(tRef.current('toastAutomationPaused', { limit }));
      }

      if (countdownQueued.length > 0) {
        startCountdown(countdownQueued, delayMs);
      }
      if (instantQueued.length > 0) {
        void runBatchAndInsert(instantQueued);
      }
    },
    [runBatchAndInsert, showToast, startCountdown, updatePendingCalls],
  );

  const enableFullAuto = useCallback(() => {
    clearAutoRoundPause();
    const next = persistSettings({
      approvalMode: 'instant',
      autoExecute: true,
      confirmHighRisk: false,
      autoInsert: true,
      autoSend: true,
    });
    flushPendingCallsWithPolicy(next);
    showToast(tRef.current('toastFullAutoEnabled'));
  }, [clearAutoRoundPause, flushPendingCallsWithPolicy, persistSettings, showToast]);

  const scanDomCalls = useCallback(
    (forceIncludeExisting = false) => {
      if (!isActive() || !settingsLoadedRef.current) return;
      const currentKey = getConversationKey();
      if (currentKey !== conversationKeyRef.current) {
        const isFirstTurnMigration = adapter.isSameConversation(conversationKeyRef.current, currentKey);
        conversationKeyRef.current = currentKey;
        const nextSessionId = resolveCurrentChatSessionId();
        setChatSessionId(prev => (prev === nextSessionId ? prev : nextSessionId));
        if (!isFirstTurnMigration) {
          customReminderRoundsRef.current = 0;
          processedSignaturesRef.current.clear();
          processedRepliesRef.current = new WeakMap();
          pendingStableScanRef.current = null;
          if (stableTimerRef.current) {
            clearTimeout(stableTimerRef.current);
            stableTimerRef.current = null;
          }
          clearCountdown();
          // A new conversation is a fresh start for the automation budget too.
          autoRoundsRef.current = resetAutoRounds();
          setAutoRounds(autoRoundsRef.current);
          updatePendingCalls(() => []);
          setRecords([]);
          turnRoundRef.current = 0;
          activeTurnRef.current = null;
          turnAnchorMapRef.current.clear();
          pendingEndTurnRef.current = null;
          if (endTurnTimerRef.current) {
            clearTimeout(endTurnTimerRef.current);
            endTurnTimerRef.current = null;
          }
          seedExistingHistoryCalls();
          return;
        }
      }

      if (adapter.isGenerating()) return;

      const blocks = getAssistantBlocks();
      const pendingValid: Array<{ call: ParsedToolCall; seen: SeenCalls; sig: string }> = [];
      const pendingErrors: Array<{ call: ParsedToolCall; seen: SeenCalls; sig: string }> = [];

      for (const { text, seen } of blocks) {
        for (const call of parseAnimaCalls(text)) {
          const sig = call.parseError ? call.rawBlock : callSignature(call);
          const previous = seen.get(sig);
          const recheckingHistory = forceIncludeExisting &&
            (!adapter.getLatestAssistantMessage || previous === 'history');
          if (previous && !recheckingHistory) continue;
          if (call.parseError) {
            pendingErrors.push({ call, seen, sig });
          } else {
            pendingValid.push({ call, seen, sig });
          }
        }
      }

      if (pendingValid.length === 0 && pendingErrors.length === 0) {
        pendingStableScanRef.current = null;
        if (
          activeTurnRef.current &&
          pendingCallsRef.current.length === 0 &&
          runningBatchRef.current === 0
        ) {
          const latestReply = adapter.getLatestAssistantMessage?.();
          const latestText = latestReply?.text ?? blocks[blocks.length - 1]?.text ?? '';
          if (latestText.trim().length > 0 && parseAnimaCalls(latestText).length === 0) {
            const now = Date.now();
            const prevEnd = pendingEndTurnRef.current;
            if (!prevEnd || prevEnd.text !== latestText) {
              pendingEndTurnRef.current = { text: latestText, since: now };
              if (endTurnTimerRef.current) clearTimeout(endTurnTimerRef.current);
              endTurnTimerRef.current = setTimeout(() => {
                endTurnTimerRef.current = null;
                scanDomCallsRef.current(false);
              }, 500);
              return;
            }
            if (now - prevEnd.since < 480) {
              if (!endTurnTimerRef.current) {
                endTurnTimerRef.current = setTimeout(() => {
                  endTurnTimerRef.current = null;
                  scanDomCallsRef.current(false);
                }, 490 - (now - prevEnd.since));
              }
              return;
            }
            pendingEndTurnRef.current = null;
            if (endTurnTimerRef.current) {
              clearTimeout(endTurnTimerRef.current);
              endTurnTimerRef.current = null;
            }
            const finishedTurn = activeTurnRef.current;
            activeTurnRef.current = null;
            if (!finishedTurn.hasSnapshot) {
              turnAnchorMapRef.current.delete(finishedTurn.turn_id);
              if (
                finishedTurn.turn_round !== undefined &&
                turnRoundRef.current === finishedTurn.turn_round
              ) {
                turnRoundRef.current = Math.max(0, turnRoundRef.current - 1);
              }
              return;
            }
            if (latestReply?.source) {
              turnAnchorMapRef.current.set(finishedTurn.turn_id, new WeakRef(latestReply.source));
            }
            const summary = extractTurnSummary(latestText, 200);
            if (summary) {
              setFileSnapshots(prev =>
                prev.map(item =>
                  item.turn_id === finishedTurn.turn_id
                    ? { ...item, turn_summary: summary }
                    : item,
                ),
              );
              void sendRuntime({
                type: 'ANIMA_SET_TURN_SUMMARY',
                turnId: finishedTurn.turn_id,
                summary,
              });
            }
          } else {
            pendingEndTurnRef.current = null;
          }
        }
        return;
      }

      if (!forceIncludeExisting) {
        const snapshotText = blocks.map(b => b.text).join('\n\n---\n\n');
        const now = Date.now();
        const prevStable = pendingStableScanRef.current;
        if (!prevStable || prevStable.text !== snapshotText) {
          pendingStableScanRef.current = { text: snapshotText, since: now };
          if (stableTimerRef.current) clearTimeout(stableTimerRef.current);
          stableTimerRef.current = setTimeout(() => {
            stableTimerRef.current = null;
            scanDomCallsRef.current(false);
          }, 320);
          return;
        }
        if (now - prevStable.since < 300) {
          if (!stableTimerRef.current) {
            stableTimerRef.current = setTimeout(() => {
              stableTimerRef.current = null;
              scanDomCallsRef.current(false);
            }, 310 - (now - prevStable.since));
          }
          return;
        }
      }

      pendingStableScanRef.current = null;
      if (stableTimerRef.current) {
        clearTimeout(stableTimerRef.current);
        stableTimerRef.current = null;
      }

      for (const item of pendingErrors) item.seen.set(item.sig, 'detected');
      for (const item of pendingValid) item.seen.set(item.sig, 'detected');

      const limit = settingsRef.current.maxAutoRounds;
      let turnRoundRegistered = false;

      if (pendingErrors.length > 0) {
        const errorRecords: CallExecutionRecord[] = pendingErrors.map(item => ({
          uid: nextUid(),
          id: item.call.id,
          name: item.call.name,
          arguments: item.call.arguments,
          status: 'error',
          resultText: item.call.parseError,
          isError: true,
          timestamp: Date.now(),
        }));
        setRecords(prev => [...errorRecords, ...prev]);

        if (settingsRef.current.autoInsert) {
          const feedback = pendingErrors.map(item => formatParseErrorFeedback(item.call)).join('\n\n');
          let allowSend = settingsRef.current.autoSend;
          if (allowSend) {
            if (!canAutoRun(autoRoundsRef.current, limit)) {
              allowSend = false;
            } else {
              const { state, justPaused } = registerAutoRound(autoRoundsRef.current, limit);
              autoRoundsRef.current = state;
              setAutoRounds(state);
              turnRoundRegistered = true;
              if (justPaused) {
                showToast(tRef.current('toastAutomationPaused', { limit }));
              }
            }
          }
          void insertAndMaybeSend(feedback, 'parse-error', getConversationKey(), allowSend);
          showToast(tRef.current('toastParseErrorSent'));
        }
      }

      if (pendingValid.length === 0) return;

      const policy = approvalPolicyFromSettings(settingsRef.current);
      const instantQueued: QueuedCall[] = [];
      const countdownQueued: QueuedCall[] = [];
      const manualQueued: QueuedCall[] = [];
      let delayMs = 0;

      for (const item of pendingValid) {
        const queued: QueuedCall = { uid: nextUid(), call: item.call };
        const resolved = resolveTier(item.call.name, policy);
        if (resolved.tier === 'instant') {
          instantQueued.push(queued);
        } else if (resolved.tier === 'manual') {
          manualQueued.push(queued);
        } else {
          countdownQueued.push(queued);
          delayMs = Math.max(delayMs, resolved.delayMs);
        }
      }

      // The automation brake. Once the budget is spent, everything that would
      // have run on its own falls back to manual approval instead — the loop
      // stops advancing rather than stopping dead, so nothing is lost.
      const braked = !turnRoundRegistered && !canAutoRun(autoRoundsRef.current, limit);
      const autoToManual = braked ? [...countdownQueued, ...instantQueued] : [];
      const allManual = [...manualQueued, ...autoToManual];

      if (allManual.length > 0) {
        updatePendingCalls(prev => [...prev, ...allManual]);
        setRecords(prev => [
          ...allManual.map(q => ({
            uid: q.uid,
            id: q.call.id,
            name: q.call.name,
            arguments: q.call.arguments,
            status: 'awaiting_approval' as const,
            timestamp: Date.now(),
          })),
          ...prev,
        ]);
      }

      if (braked) return;

      // One assistant turn handled without a human is one round, whether it
      // went through the countdown or ran instantly.
      if (!turnRoundRegistered && (countdownQueued.length > 0 || instantQueued.length > 0)) {
        const { state, justPaused } = registerAutoRound(autoRoundsRef.current, limit);
        autoRoundsRef.current = state;
        setAutoRounds(state);
        if (justPaused) {
          showToast(tRef.current('toastAutomationPaused', { limit }));
        }
      }

      if (countdownQueued.length > 0) {
        startCountdown(countdownQueued, delayMs);
      }

      if (instantQueued.length > 0) {
        void runBatchAndInsert(instantQueued);
      }
    },
    [
      adapter,
      clearCountdown,
      getAssistantBlocks,
      insertAndMaybeSend,
      isActive,
      nextUid,
      runBatchAndInsert,
      seedExistingHistoryCalls,
      showToast,
      startCountdown,
      updatePendingCalls,
    ],
  );
  scanDomCallsRef.current = scanDomCalls;

  const syncInlineChip = useCallback(() => {
    if (!inlineChipRef.current) {
      inlineChipRef.current = new InlineChipController();
    }
    try {
      inlineChipRef.current.sync({
        enabled: settingsRef.current.showInlineChip,
        anchor: adapter.getInlineAnchor(),
        status: snapshot.status,
        enabledCount: enabledTools.size,
        totalCount: snapshot.counts.total,
        pendingAuthCount: snapshot.pendingGrants.length + pendingCalls.length,
        theme: effectiveTheme,
        onInsertTools: () => insertInstructionsRef.current(),
        onOpenSidebar: () => setOpen(true),
      });
    } catch {
      // Host DOM mutations or Trusted Types policies must not unmount the sidebar
    }
  }, [
    adapter,
    effectiveTheme,
    enabledTools.size,
    pendingCalls.length,
    snapshot.counts.total,
    snapshot.pendingGrants.length,
    snapshot.status,
  ]);

  useEffect(() => {
    syncInlineChip();
  }, [syncInlineChip, settings.showInlineChip]);

  useEffect(() => {
    return () => {
      inlineChipRef.current?.unmount();
    };
  }, []);

  // Batch DOM mutations. The timer also checks the context when the page is idle.
  // Fall back to setTimeout while the tab is hidden/occluded because Chromium
  // pauses requestAnimationFrame when another window covers the browser.
  useEffect(() => {
    let frame: number | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const scan = () => {
      frame = undefined;
      timer = undefined;
      if (!isActive()) return;
      try {
        scanDomCalls();
      } catch {
        // Keep observer alive across transient site DOM errors
      }
      try {
        syncInlineChip();
      } catch {
        // Keep observer alive across transient anchor errors
      }
    };
    const scheduleScan = () => {
      if (document.hidden) {
        if (frame !== undefined) {
          cancelAnimationFrame(frame);
          frame = undefined;
        }
        timer ??= setTimeout(scan, 100);
        return;
      }
      if (timer !== undefined) {
        clearTimeout(timer);
        timer = undefined;
      }
      frame ??= requestAnimationFrame(scan);
    };
    const onVisibility = () => {
      if (!isActive()) return;
      if (document.hidden && frame !== undefined) {
        cancelAnimationFrame(frame);
        frame = undefined;
        timer ??= setTimeout(scan, 100);
      } else if (!document.hidden && timer !== undefined) {
        clearTimeout(timer);
        timer = undefined;
        frame ??= requestAnimationFrame(scan);
      }
    };
    const observer = new MutationObserver(scheduleScan);
    observer.observe(document.documentElement, {
      childList: true,
      subtree: true,
      characterData: true,
    });
    document.addEventListener('visibilitychange', onVisibility);
    const interval = setInterval(() => {
      if (isActive()) scheduleScan();
    }, 600);
    return () => {
      observer.disconnect();
      document.removeEventListener('visibilitychange', onVisibility);
      clearInterval(interval);
      if (frame !== undefined) cancelAnimationFrame(frame);
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [isActive, scanDomCalls, syncInlineChip]);

  const toggleTool = (name: string) => {
    setEnabledTools(prev => {
      const next = new Set(prev);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      void chrome.storage.local.set({ [ENABLED_STORAGE_KEY]: [...next] });
      return next;
    });
  };

  const handleEnableAll = () => {
    const next = new Set(snapshot.tools.map(t => t.name));
    setEnabledTools(next);
    void chrome.storage.local.set({ [ENABLED_STORAGE_KEY]: [...next] });
  };

  const handleDisableAll = () => {
    const next = new Set<string>();
    setEnabledTools(next);
    void chrome.storage.local.set({ [ENABLED_STORAGE_KEY]: [] });
  };

  const handleUnforge = async (name: string) => {
    const res = await sendRuntime({
      type: 'ANIMA_CALL_TOOL',
      name: 'unforge_tool',
      arguments: { name },
    });
    if (res?.ok) {
      showToast(`Unforged: ${name}`);
      await sendRuntime({ type: 'ANIMA_REFRESH_TOOLS' });
    } else {
      showToast(`Failed to unforge ${name}: ${res?.error ?? res?.text}`);
    }
  };

  const handleApproveGrant = async (grant: PendingGrant) => {
    setBusyGrantId(grant.id);
    try {
      const res = (await sendRuntime({
        type: 'ANIMA_APPROVE_GRANT',
        id: grant.id,
      })) as GrantApprovalResult;
      if (!res?.ok) {
        showToast(`Authorization failed: ${res?.error ?? 'unknown error'}`);
        return;
      }
      showToast(res.message ?? 'Capability authorized & activated');
      const resultBlock = formatAuthorizedCapabilityResult(grant, res);
      await insertAndMaybeSend(resultBlock, `grant-${grant.action.kind}`);
    } finally {
      setBusyGrantId(null);
    }
  };

  const handleDenyGrant = async (grant: PendingGrant) => {
    setBusyGrantId(grant.id);
    try {
      const res = await sendRuntime({ type: 'ANIMA_DENY_GRANT', id: grant.id });
      if (!res?.ok) {
        showToast(`Failed to deny: ${res?.error}`);
        return;
      }
      showToast(tRef.current('toastCapabilityDenied'));
      const block = formatToolResultBlock(
        grant.id,
        'propose_capability',
        `User DENIED capability request (${grant.action.kind}). Do not retry without explicit user instruction.`,
        true,
      );
      await insertAndMaybeSend(block);
    } finally {
      setBusyGrantId(null);
    }
  };

  const handleLoadAudit = async () => {
    const next = !showAudit;
    setShowAudit(next);
    if (next) {
      const res = await sendRuntime({ type: 'ANIMA_GET_AUDIT', limit: 30 });
      if (res?.ok && Array.isArray(res.entries)) {
        setAuditEntries(res.entries);
      }
    }
  };

  const handleLoadSnapshots = useCallback(async () => {
    if (!isActive()) return;
    setSnapLoading(true);
    try {
      const res = await sendRuntime({
        type: 'ANIMA_LIST_SNAPSHOTS',
      });
      if (res?.ok && Array.isArray(res.snapshots)) {
        setFileSnapshots(res.snapshots);
        setSnapVisibleGroups(20);
        // Drop cached 'current' diffs so restore previews always reflect latest disk state.
        setSnapDiffCache(prev => {
          const next: Record<string, SnapshotDiffResponse> = {};
          for (const [k, v] of Object.entries(prev)) {
            if (k.endsWith(':change')) next[k] = v;
          }
          return next;
        });
      }
    } finally {
      if (isActive()) setSnapLoading(false);
    }
  }, [isActive]);

  const filteredSnapshots = useMemo(() => {
    const q = snapFilter.trim().toLowerCase();
    if (!q) return fileSnapshots;
    return fileSnapshots.filter(
      item =>
        item.path.toLowerCase().includes(q) ||
        Boolean(item.from_path && item.from_path.toLowerCase().includes(q)) ||
        item.tool.toLowerCase().includes(q) ||
        item.id.toLowerCase().includes(q),
    );
  }, [fileSnapshots, snapFilter]);

  const turnGroups = useMemo(
    () => groupSnapshotsByTurn(filteredSnapshots),
    [filteredSnapshots],
  );

  const handleLoadSnapshotDiff = useCallback(
    async (id: string, mode: 'change' | 'current') => {
      const cacheKey = `${id}:${mode}`;
      if (mode === 'change' && snapDiffCache[cacheKey]) {
        return;
      }
      setSnapDiffLoading(true);
      try {
        const res = (await sendRuntime({
          type: 'ANIMA_GET_SNAPSHOT_DIFF',
          id,
          mode,
        })) as SnapshotDiffResponse;
        if (res) {
          setSnapDiffCache(prev => ({ ...prev, [cacheKey]: res }));
        }
      } finally {
        if (isActive()) setSnapDiffLoading(false);
      }
    },
    [isActive, snapDiffCache],
  );

  const handleToggleSnapshotDiff = async (id: string) => {
    if (expandedSnapId === id) {
      setExpandedSnapId(null);
      return;
    }
    setExpandedSnapId(id);
    await handleLoadSnapshotDiff(id, snapDiffMode);
  };

  const handleSwitchDiffMode = async (id: string, mode: 'change' | 'current') => {
    setSnapDiffMode(mode);
    await handleLoadSnapshotDiff(id, mode);
  };

  const handleRestoreSnapshot = async (id: string) => {
    setRestoringSnapId(id);
    try {
      const res = (await sendRuntime({
        type: 'ANIMA_RESTORE_SNAPSHOT',
        id,
      })) as SnapshotRestoreResponse;
      if (res?.ok) {
        setConfirmRestoreId(null);
        setSnapDiffCache({});
        showToast(
          res.backup_snapshot_id
            ? t('toastSnapshotRestored', { backup: res.backup_snapshot_id })
            : t('toastSnapshotRestoredSimple'),
        );
        await handleLoadSnapshots();
      } else {
        showToast(t('toastSnapshotRestoreFailed', { error: res?.error ?? 'unknown error' }));
      }
    } finally {
      if (isActive()) setRestoringSnapId(null);
    }
  };

  const handleLocateTurn = (turnId: string) => {
    const el = turnAnchorMapRef.current.get(turnId)?.deref();
    if (!el || !el.isConnected) return;
    el.scrollIntoView({ behavior: 'smooth', block: 'start' });
    if (el instanceof HTMLElement) {
      const prevOutline = el.style.outline;
      const prevOffset = el.style.outlineOffset;
      const prevRadius = el.style.borderRadius;
      el.style.outline = '2px solid #2563eb';
      el.style.outlineOffset = '4px';
      el.style.borderRadius = '8px';
      setTimeout(() => {
        if (el.isConnected) {
          el.style.outline = prevOutline;
          el.style.outlineOffset = prevOffset;
          el.style.borderRadius = prevRadius;
        }
      }, 1600);
    }
  };

  const handleRestoreTurn = async (turnId: string) => {
    setRestoringTurnId(turnId);
    try {
      const res = (await sendRuntime({
        type: 'ANIMA_RESTORE_TURN',
        turnId,
      })) as SnapshotTurnRestoreResponse;
      if (res?.ok) {
        setConfirmRestoreTurnId(null);
        setSnapDiffCache({});
        const count = res.restored_count ?? 0;
        const failed = res.errors?.length ?? 0;
        showToast(
          failed > 0
            ? t('toastTurnRestoredPartial', { count, failed })
            : t('toastTurnRestored', { count }),
        );
        await handleLoadSnapshots();
      } else {
        showToast(t('toastSnapshotRestoreFailed', { error: res?.error ?? 'unknown error' }));
      }
    } finally {
      if (isActive()) setRestoringTurnId(null);
    }
  };

  const handleClearSnapshots = async () => {
    const res = await sendRuntime({ type: 'ANIMA_CLEAR_SNAPSHOTS' });
    if (res?.ok) {
      setFileSnapshots([]);
      setExpandedSnapId(null);
      setSnapDiffCache({});
      setConfirmRestoreId(null);
      setConfirmRestoreTurnId(null);
      setToggledTurnKeys({});
      setExpandedNoteKeys({});
      showToast(t('toastSnapshotsCleared'));
    }
  };

  useEffect(() => {
    if (tab === 'snapshots' && snapshot.status === 'connected') {
      void handleLoadSnapshots();
    }
  }, [tab, snapshot.status, records.length, handleLoadSnapshots]);

  const handleLoadDaemonSnapCfg = useCallback(async () => {
    if (!isActive()) return;
    try {
      const res = await sendRuntime({ type: 'ANIMA_GET_SNAPSHOT_CONFIG' });
      if (!isActive()) return;
      if (res?.ok && res.snapshots) {
        setDaemonSnapCfg({
          enabled: Boolean(res.snapshots.enabled),
          snapshot_exec_command: Boolean(res.snapshots.snapshot_exec_command),
        });
      }
    } catch {
      // Ignore transient daemon disconnect
    }
  }, [isActive]);

  const handleUpdateDaemonSnapCfg = async (patch: {
    enabled?: boolean;
    snapshot_exec_command?: boolean;
  }) => {
    if (!isActive() || savingSnapCfg) return;
    setSavingSnapCfg(true);
    try {
      const res = await sendRuntime({
        type: 'ANIMA_UPDATE_SNAPSHOT_CONFIG',
        ...patch,
      });
      if (!isActive()) return;
      if (res?.ok && res.snapshots) {
        setDaemonSnapCfg({
          enabled: Boolean(res.snapshots.enabled),
          snapshot_exec_command: Boolean(res.snapshots.snapshot_exec_command),
        });
        showToast(t('toastSnapshotConfigSaved'));
      } else {
        showToast(t('toastSnapshotConfigFailed', { error: res?.error ?? 'unknown error' }));
      }
    } finally {
      if (isActive()) setSavingSnapCfg(false);
    }
  };

  const handleLoadProjectContext = useCallback(
    async (overrideFiles?: string[]): Promise<ProjectContextResponse | null> => {
      if (snapshot.status !== 'connected') {
        setProjectContext(null);
        return null;
      }
      const cur = settingsRef.current;
      const files =
        overrideFiles !== undefined
          ? overrideFiles
          : cur.enableProjectRules
            ? cur.projectRuleFiles
            : [];
      const res = (await sendRuntime({
        type: 'ANIMA_GET_PROJECT_CONTEXT',
        files,
        sessionId: resolveCurrentChatSessionId(),
      })) as ProjectContextResponse | undefined;
      if (res?.ok) {
        setProjectContext(res);
        return res;
      }
      return null;
    },
    [snapshot.status],
  );

  useEffect(() => {
    if (snapshot.status === 'connected') {
      const files = settings.enableProjectRules ? settings.projectRuleFiles : [];
      void handleLoadProjectContext(files);
    } else {
      setProjectContext(null);
    }
  }, [
    snapshot.status,
    settings.enableProjectRules,
    settings.projectRuleFiles,
    chatSessionId,
    handleLoadProjectContext,
  ]);

  useEffect(() => {
    if (tab === 'settings' && snapshot.status === 'connected') {
      void handleLoadDaemonSnapCfg();
    }
  }, [tab, snapshot.status, handleLoadDaemonSnapCfg]);


  const handleInsertInstructions = async () => {
    if (!isActive()) return;
    let targetTools = snapshot.tools.filter(t => enabledTools.has(t.name));
    let routedQuery: string | undefined;

    if (settings.bm25Routing && targetTools.length > 0) {
      const draft = adapter.getInputText().trim();
      if (draft) {
        try {
          const res = await sendRuntime({
            type: 'ANIMA_ROUTE_TOOLS',
            query: draft,
            topK: settings.bm25TopK,
            alwaysInclude: ['read_file', 'edit_file', 'propose_capability', 'search_tools', 'save_session', 'load_session'],
          });
          if (res?.ok && Array.isArray(res.tools)) {
            const routedList = (res.tools as AnimaTool[]).filter(t => enabledTools.has(t.name));
            if (routedList.length > 0) {
              targetTools = routedList;
              routedQuery = draft;
            }
          }
        } catch {
          // Fallback to full enabled list
        }
      }
    }

    if (!isActive()) return;
    const latestCtx = await handleLoadProjectContext();
    if (!isActive()) return;
    const instructions = buildAnimaInstructions(
      targetTools,
      routedQuery,
      settingsRef.current.customInstructions,
      {
        deferLargeUpstreams: settings.deferLargeUpstreams && !routedQuery,
        projectContext: latestCtx,
      },
    );
    const ok = await adapter.insertText(instructions);
    if (ok) {
      customReminderRoundsRef.current = 0;
    }
    showToast(
      ok
        ? `Inserted ${targetTools.length} tool specs${routedQuery ? ' (BM25 routed)' : ''}`
        : 'Could not locate chat input box',
    );
  };

  const handleInsertCustomRules = async () => {
    if (!isActive()) return;
    const block = formatCustomRulesBlock(settingsRef.current.customInstructions);
    if (!block) {
      showToast(t('toastCustomRulesEmpty'));
      return;
    }
    const ok = await adapter.insertText(block);
    if (ok) {
      customReminderRoundsRef.current = 0;
      showToast(t('toastCustomRulesInserted'));
    } else {
      showToast(t('toastInsertFailed'));
    }
  };

  const handleInsertSessionPrompt = async (kind: 'progress' | 'summarize' | 'resume') => {
    if (!isActive()) return;
    const latestCtx =
      kind === 'summarize' ? ((await handleLoadProjectContext()) ?? projectContext) : projectContext;
    if (!isActive()) return;
    const text =
      kind === 'progress'
        ? t('sessionPromptSaveProgress')
        : kind === 'summarize'
          ? latestCtx?.session?.has_progress
            ? t('sessionPromptSummarize')
            : t('sessionPromptSummarizeDirect')
          : t('sessionPromptResume');
    const ok = await adapter.insertText(text);
    showToast(ok ? t('toastSessionPromptInserted') : t('toastInsertFailed'));
  };

  const handleToggleProjectRuleFile = (fileName: string, checked: boolean) => {
    const cur = settings.projectRuleFiles;
    const next = checked
      ? PROJECT_RULE_FILE_OPTIONS.filter(f => f === fileName || cur.includes(f))
      : cur.filter(f => f !== fileName);
    persistSettings({ projectRuleFiles: next });
  };

  refreshProjectContextRef.current = () => {
    void handleLoadProjectContext();
  };

  insertInstructionsRef.current = () => {
    void handleInsertInstructions();
  };

  // Approving or denying is a human in the loop, which is exactly what the
  // brake was waiting for: give the budget back.
  const handleApproveCall = (queued: QueuedCall) => {
    updatePendingCalls(prev => prev.filter(c => c.uid !== queued.uid));
    clearAutoRoundPause();
    void runBatchAndInsert([queued]);
  };

  const handleApproveAndAutoAllow = () => {
    enableFullAuto();
  };

  const handleDenyCall = (queued: QueuedCall) => {
    clearAutoRoundPause();
    rejectCalls([queued], DENY_REASON);
  };

  const filteredTools = useMemo(() => {
    const q = search.trim().toLowerCase();
    return snapshot.tools.filter(
      t =>
        !q ||
        t.name.toLowerCase().includes(q) ||
        t.description.toLowerCase().includes(q),
    );
  }, [snapshot.tools, search]);

  const grouped = useMemo(() => {
    return {
      forged: filteredTools.filter(t => t.origin === 'forged'),
      upstream: filteredTools.filter(t => t.origin === 'upstream'),
      builtin: filteredTools.filter(t => t.origin === 'builtin'),
    };
  }, [filteredTools]);

  const renderGrantCard = (grant: PendingGrant) => {
    const a = grant.action;
    const isBusy = busyGrantId === grant.id;
    let headline = '';
    let detail = '';
    if (a.kind === 'add_root') {
      headline = `Add Workspace Root`;
      detail = a.path;
    } else if (a.kind === 'mount_upstream') {
      headline = `Mount External MCP (${a.name})`;
      detail = `${a.command} ${a.args.join(' ')}`.trim();
    } else if (a.kind === 'unmount_upstream') {
      headline = `Unmount External MCP (${a.name})`;
      detail = a.name;
    } else if (a.kind === 'forge_tool') {
      headline = `Forge New Tool: ${a.name} [${a.runtime}]`;
      detail = a.code;
    }

    return (
      <div
        key={grant.id}
        className="anima-card anima-card-grant"
      >
        <div className="anima-group-title anima-grant-title">
          <span>Capability Request</span>
          <span className="anima-badge forged">{a.kind}</span>
        </div>
        <div className="anima-strong" style={{ fontWeight: 700, marginBottom: 4 }}>{headline}</div>
        <div className="anima-secondary" style={{ fontSize: 12, marginBottom: 4 }}>{grant.reason}</div>
        <pre className="anima-pre">{detail}</pre>
        <div style={{ display: 'flex', gap: 6, marginTop: 8 }}>
          <button
            className="anima-btn primary"
            disabled={isBusy}
            onClick={() => void handleApproveGrant(grant)}
          >
            {isBusy ? 'Activating...' : 'Authorize & Activate'}
          </button>
          <button
            className="anima-btn danger"
            disabled={isBusy}
            onClick={() => void handleDenyGrant(grant)}
          >
            Deny
          </button>
        </div>
      </div>
    );
  };

  const renderToolGroup = (title: string, items: AnimaTool[], badgeClass: string) => {
    if (items.length === 0) return null;
    return (
      <div className="anima-card" key={title}>
        <div className="anima-group-title">
          <span>{title}</span>
          <span>{items.length}</span>
        </div>
        {items.map(tool => {
          const isExpanded = expandedTool === tool.name;
          return (
            <div key={tool.name} className="anima-tool-row">
              <input
                type="checkbox"
                checked={enabledTools.has(tool.name)}
                onChange={() => toggleTool(tool.name)}
              />
              <div style={{ flex: 1, minWidth: 0 }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                  <span
                    className="anima-strong"
                    style={{ fontWeight: 600, cursor: 'pointer' }}
                    onClick={() => setExpandedTool(isExpanded ? null : tool.name)}
                  >
                    {tool.name}
                  </span>
                  <span className={`anima-badge ${badgeClass}`}>
                    {tool.origin === 'forged'
                      ? tool.runtime ?? 'forged'
                      : tool.origin === 'upstream'
                        ? tool.upstream_name ?? 'upstream'
                        : 'builtin'}
                  </span>
                </div>
                <div className="anima-muted" style={{ fontSize: 11, marginTop: 2 }}>
                  {tool.description}
                </div>
                {isExpanded && (
                  <div>
                    <pre className="anima-pre">
                      {JSON.stringify(tool.inputSchema, null, 2)}
                    </pre>
                    {tool.origin === 'forged' && tool.code && (
                      <pre className="anima-pre">{tool.code}</pre>
                    )}
                    {tool.origin === 'forged' && (
                      <div style={{ marginTop: 6 }}>
                        <button
                          className="anima-btn danger"
                          onClick={() => void handleUnforge(tool.name)}
                        >
                          Unforge Tool
                        </button>
                      </div>
                    )}
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    );
  };

  const totalPendingBadge = snapshot.pendingGrants.length + pendingCalls.length;

  const extVersion = bridgeVersion();
  const versionMismatch = isVersionMismatch(extVersion, snapshot.daemonVersion);
  const versionTitle = versionMismatch
    ? t('versionMismatch', { bridge: extVersion, daemon: snapshot.daemonVersion ?? '?' })
    : `${t('versionBridge')} v${extVersion} · ${t('versionDaemon')} ${
        snapshot.daemonVersion ? `v${snapshot.daemonVersion}` : t('versionUnknown')
      }`;
  const brakeOn = isBrakeEnabled(settings.maxAutoRounds);
  const isFullAuto =
    settings.approvalMode === 'instant' &&
    !settings.confirmHighRisk &&
    settings.autoInsert &&
    settings.autoSend;

  /**
   * The cancel affordance has to be reachable without opening the drawer,
   * otherwise the countdown is invisible most of the time and degrades into
   * plain instant execution.
   */
  const renderCountdownBar = (inline: boolean) => {
    if (!countdown) return null;
    const seconds = Math.max(0, countdown.remainingMs / 1000);
    const percent =
      countdown.totalMs > 0
        ? Math.max(0, Math.min(100, (countdown.remainingMs / countdown.totalMs) * 100))
        : 0;
    const risky = countdown.riskyNames.length > 0;
    return (
      <div
        className={`anima-countdown${inline ? ' inline' : ''}${risky ? ' high-risk' : ''}`}
        role="alert"
        aria-live="assertive"
      >
        <div className="anima-countdown-row">
          <span className="anima-countdown-clock">{seconds.toFixed(1)}s</span>
          <span className="anima-countdown-label" title={countdown.label}>
            Auto-running {countdown.label}
          </span>
          <button className="anima-btn danger" onClick={cancelCountdown}>
            Cancel
          </button>
          <button className="anima-btn primary" onClick={runCountdownNow}>
            Run now
          </button>
        </div>
        <div className="anima-countdown-track">
          <div className="anima-countdown-fill" style={{ width: `${percent}%` }} />
        </div>
        {risky && (
          <div className="anima-countdown-detail">
            high-risk: {countdown.riskyNames.join(', ')}
          </div>
        )}
        {countdown.paused && (
          <div className="anima-countdown-paused">
            Paused while this tab is in the background.
          </div>
        )}
      </div>
    );
  };

  if (!open) {
    return (
      <>
        <button className="anima-fab" onClick={() => setOpen(true)}>
          <AnimaMarkIcon size={16} />
          <span className={`anima-dot ${snapshot.status}`} />
          <span>{t('pill')}</span>
          <span style={{ opacity: 0.72, fontWeight: 500 }}>
            ({enabledTools.size}/{snapshot.counts.total})
          </span>
          {totalPendingBadge > 0 && (
            <span className="anima-badge forged">
              {totalPendingBadge} {t('authBadge')}
            </span>
          )}
        </button>
        {renderCountdownBar(false)}
        {toast && (
          <div className="anima-toast anima-toast-floating" role="status">{toast}</div>
        )}
      </>
    );
  }


  return (
    <div className="anima-drawer">
      <div className="anima-header">
        <div className="anima-brand">
          <AnimaMarkIcon size={18} />
          <span className={`anima-dot ${snapshot.status}`} />
          <span>{t('brand')}</span>
          <span className="anima-site-pill">
            {adapter.label}
            {adapter.subMode?.() ? ` · ${adapter.subMode()}` : ''}
          </span>
        </div>
        <button className="anima-btn" onClick={() => setOpen(false)}>
          {t('hide')}
        </button>
      </div>

      <div className="anima-version-bar" title={versionTitle}>
        <span>
          {t('versionBridge')} v{extVersion}
        </span>
        <span>·</span>
        <span>
          {t('versionDaemon')}{' '}
          {snapshot.daemonVersion ? `v${snapshot.daemonVersion}` : t('versionUnknown')}
        </span>
        {versionMismatch && (
          <span className="anima-badge warn">
            !
          </span>
        )}
      </div>

      <div className="anima-tabs">
        <button
          className={`anima-tab ${tab === 'tools' ? 'active' : ''}`}
          onClick={() => setTab('tools')}
        >
          {t('tabTools')} ({snapshot.counts.total})
        </button>
        <button
          className={`anima-tab ${tab === 'activity' ? 'active' : ''}`}
          onClick={() => setTab('activity')}
        >
          {t('tabActivity')} {totalPendingBadge > 0 ? `(${totalPendingBadge})` : ''}
        </button>
        <button
          className={`anima-tab ${tab === 'snapshots' ? 'active' : ''}`}
          onClick={() => setTab('snapshots')}
        >
          {t('tabSnapshots')} {fileSnapshots.length > 0 ? `(${fileSnapshots.length})` : ''}
        </button>
        <button
          className={`anima-tab ${tab === 'settings' ? 'active' : ''}`}
          onClick={() => setTab('settings')}
        >
          {t('tabSettings')}
        </button>
      </div>

      <div className="anima-body">
        {renderCountdownBar(true)}
        {toast && <div className="anima-toast" role="status">{toast}</div>}
        {snapshot.error && (
          <div className="anima-card anima-card-error">
            {snapshot.error}
          </div>
        )}

        {/* The brake has engaged: say so wherever the user happens to be. */}
        {autoRounds.paused && brakeOn && (
          <div className="anima-card anima-card-warn">
            <div className="anima-group-title anima-warn-text">
              <span>{t('autoRunsPausedTitle')}</span>
            </div>
            <div className="anima-secondary" style={{ fontSize: 12, marginTop: 4 }}>
              {t('autoRunsPausedBody', { limit: settings.maxAutoRounds })}
            </div>
            <button
              className="anima-btn primary"
              style={{ marginTop: 8 }}
              onClick={() => {
                clearAutoRoundPause();
                showToast(t('toastAutomationResumed'));
              }}
            >
              {t('resumeAutomation')}
            </button>
          </div>
        )}

        {/* Always surface pending Capability Authorizations across tabs */}
        {snapshot.pendingGrants.map(renderGrantCard)}

        {tab === 'tools' && (
          <>
            <div className="anima-toolbar">
              <input
                className="anima-input"
                placeholder={t('searchPlaceholder')}
                value={search}
                onChange={e => setSearch(e.target.value)}
              />
              <button
                className="anima-btn"
                onClick={() => void sendRuntime({ type: 'ANIMA_REFRESH_TOOLS' })}
              >
                {t('refresh')}
              </button>
            </div>
            <div className="anima-toolbar anima-muted" style={{ justifyContent: 'space-between', fontSize: 11 }}>
              <span>
                {t('enabledCount')}: {enabledTools.size}/{snapshot.counts.total} &bull; {t('forgedCount')}: {snapshot.counts.forged} &bull; {t('upstreamCount')}: {snapshot.counts.upstream}
              </span>
              <span style={{ display: 'flex', gap: 6 }}>
                <button className="anima-btn" onClick={handleEnableAll}>{t('all')}</button>
                <button className="anima-btn" onClick={handleDisableAll}>{t('none')}</button>
              </span>
            </div>

            {renderToolGroup(t('groupForged'), grouped.forged, 'forged')}
            {renderToolGroup(t('groupUpstream'), grouped.upstream, 'upstream')}
            {renderToolGroup(t('groupBuiltin'), grouped.builtin, 'builtin')}
          </>
        )}

        {tab === 'activity' && (
          <>
            <div className="anima-toolbar" style={{ justifyContent: 'space-between' }}>
              <button className="anima-btn" onClick={() => scanDomCalls(true)}>
                {t('rescanLatest')}
              </button>
              <button className="anima-btn" onClick={() => void handleLoadAudit()}>
                {showAudit ? t('hideDaemonAudit') : t('daemonAudit')}
              </button>
            </div>

            {showAudit && (
              <div className="anima-card">
                <div className="anima-group-title">
                  <span>{t('recentDaemonAudit')}</span>
                  <span>{auditEntries.length}</span>
                </div>
                <pre className="anima-pre">
                  {auditEntries.length === 0
                    ? t('noAuditRecords')
                    : auditEntries
                        .map(
                          e =>
                            `[${e.event}] ${e.target}${e.origin ? ` (${e.origin})` : ''}${e.duration_ms !== undefined ? ` ${e.duration_ms}ms` : ''}${e.is_error ? ' ERR' : ''}`,
                        )
                        .join('\n')}
                </pre>
              </div>
            )}

            {pendingCalls.length > 0 && (
              <div className="anima-card anima-card-warn">
                <div className="anima-group-title anima-warn-text">
                  <span>{t('awaitingApproval')}</span>
                  <span>{pendingCalls.length}</span>
                </div>
                {pendingCalls.map(queued => (
                  <div key={queued.uid} className="anima-row-divider">
                    <div style={{ fontWeight: 600 }}>
                      {queued.call.name}{' '}
                      {HIGH_RISK_TOOLS.has(queued.call.name) && (
                        <span className="anima-badge danger">
                          {t('highRisk')}
                        </span>
                      )}
                    </div>
                    <pre className="anima-pre">{JSON.stringify(queued.call.arguments, null, 2)}</pre>
                    <div style={{ display: 'flex', gap: 6, marginTop: 6, flexWrap: 'wrap' }}>
                      <button className="anima-btn primary" onClick={() => handleApproveCall(queued)}>
                        {t('approveAndRun')}
                      </button>
                      <button className="anima-btn" onClick={handleApproveAndAutoAllow}>
                        {t('approveAndAutoAllow')}
                      </button>
                      <button className="anima-btn danger" onClick={() => handleDenyCall(queued)}>
                        {t('deny')}
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}

            {records.length === 0 ? (
              <div className="anima-card anima-muted">
                {t('noToolCalls')}
              </div>
            ) : (
              records.map(rec => (
                <div key={rec.uid} className="anima-card">
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <strong>{rec.name}</strong>
                    <span className="anima-badge builtin">
                      {rec.status}
                      {rec.durationMs !== undefined ? ` · ${rec.durationMs}ms` : ''}
                    </span>
                  </div>
                  {rec.resultText && <pre className="anima-pre">{rec.resultText}</pre>}
                </div>
              ))
            )}
          </>
        )}

        {tab === 'snapshots' && (
          <>
            <div className="anima-toolbar">
              <input
                className="anima-input"
                placeholder={t('snapshotsFilterPlaceholder')}
                value={snapFilter}
                onChange={e => { setSnapFilter(e.target.value); setSnapVisibleGroups(20); setConfirmRestoreTurnId(null); }}
                onKeyDown={e => {
                  if (e.key === 'Enter') void handleLoadSnapshots();
                }}
              />
              <button
                className="anima-btn"
                disabled={snapLoading}
                onClick={() => void handleLoadSnapshots()}
              >
                {t('refresh')}
              </button>
              {fileSnapshots.length > 0 && (
                <button
                  className="anima-btn danger"
                  onClick={() => void handleClearSnapshots()}
                >
                  {t('snapshotsClear')}
                </button>
              )}
            </div>

            {turnGroups.length === 0 ? (
              <div className="anima-card anima-muted">
                {t('snapshotsEmpty')}
              </div>
            ) : (
              <>
                {(() => {
                  const firstTurnGroupKey = turnGroups.find(g => g.isTurnGroup)?.key;
                  return turnGroups.slice(0, snapVisibleGroups).map(group => {
                  const renderCard = (item: SnapshotRecord) => {
                    const isExpanded = expandedSnapId === item.id;
                    const diffRes = snapDiffCache[`${item.id}:${snapDiffMode}`];
                    const isConfirming = confirmRestoreId === item.id;
                    const isRestoring = restoringSnapId === item.id;
                    return (
                      <div key={item.id} className="anima-card">
                        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                            <span className="anima-badge builtin">{item.tool}</span>
                            <span
                              className="anima-muted"
                              style={{ fontSize: 11 }}
                              title={formatAbsoluteTime(item.timestamp_ms)}
                            >
                              {formatRelativeTime(item.timestamp_ms)}
                            </span>
                            {!item.existed && item.restorable && (
                              <span className="anima-stat-add" style={{ fontSize: 11 }}>
                                {t('snapshotCreated')} +{item.added_lines}
                              </span>
                            )}
                            {item.existed && item.restorable && item.tool !== 'move_file' && (
                              <span style={{ fontSize: 11 }}>
                                <span className="anima-stat-add">+{item.added_lines}</span>{' '}
                                <span className="anima-stat-del">-{item.removed_lines}</span>
                              </span>
                            )}
                          </div>
                          <span className="anima-muted" style={{ fontSize: 10, fontFamily: 'monospace' }}>
                            {item.id}
                          </span>
                        </div>

                        <div className="anima-snap-path">
                          {item.from_path ? `${item.from_path} → ${item.path}` : item.path}
                        </div>

                        {!item.restorable && item.skipped_reason && (
                          <div className="anima-muted" style={{ fontSize: 11, marginTop: 4 }}>
                            {item.skipped_reason}
                          </div>
                        )}

                        <div style={{ display: 'flex', gap: 6, marginTop: 8, flexWrap: 'wrap' }}>
                          <button
                            className="anima-btn"
                            disabled={!item.restorable}
                            onClick={() => void handleToggleSnapshotDiff(item.id)}
                          >
                            {isExpanded ? t('snapshotHideDiff') : t('snapshotViewDiff')}
                          </button>
                          <button
                            className="anima-btn danger"
                            disabled={!item.restorable || isRestoring}
                            onClick={() => setConfirmRestoreId(isConfirming ? null : item.id)}
                          >
                            {isRestoring ? t('snapshotRestoring') : t('snapshotRestore')}
                          </button>
                        </div>

                        {isConfirming && (
                          <div className="anima-snap-confirm">
                            <span className="anima-warn-text">{t('snapshotConfirmRestore')}</span>
                            <span style={{ display: 'flex', gap: 6 }}>
                              <button
                                className="anima-btn danger"
                                disabled={isRestoring}
                                onClick={() => void handleRestoreSnapshot(item.id)}
                              >
                                {t('snapshotConfirmYes')}
                              </button>
                              <button
                                className="anima-btn"
                                onClick={() => setConfirmRestoreId(null)}
                              >
                                {t('snapshotCancel')}
                              </button>
                            </span>
                          </div>
                        )}

                        {isExpanded && (
                          <div className="anima-diff-box">
                            <div className="anima-diff-bar">
                              <span style={{ display: 'flex', gap: 4 }}>
                                <button
                                  className={`anima-btn ${snapDiffMode === 'change' ? 'primary' : ''}`}
                                  style={{ padding: '2px 7px', fontSize: 11 }}
                                  onClick={() => void handleSwitchDiffMode(item.id, 'change')}
                                >
                                  {t('snapshotDiffChange')}
                                </button>
                                <button
                                  className={`anima-btn ${snapDiffMode === 'current' ? 'primary' : ''}`}
                                  style={{ padding: '2px 7px', fontSize: 11 }}
                                  onClick={() => void handleSwitchDiffMode(item.id, 'current')}
                                >
                                  {t('snapshotDiffCurrent')}
                                </button>
                                <button
                                  className={`anima-btn ${snapDiffWrap ? 'primary' : ''}`}
                                  style={{ padding: '2px 7px', fontSize: 11 }}
                                  onClick={() => setSnapDiffWrap(v => !v)}
                                >
                                  {t('snapshotDiffWrap')}
                                </button>
                              </span>
                              {diffRes?.note && <span>{diffRes.note}</span>}
                            </div>
                            <pre className={`anima-diff-pre ${snapDiffWrap ? 'wrap' : 'nowrap'}`}>
                              {snapDiffLoading && !diffRes ? (
                                <span className="anima-diff-line msg meta">...</span>
                              ) : diffRes && !diffRes.ok ? (
                                <span className="anima-diff-line msg del">{diffRes.error ?? t('snapshotUnavailable')}</span>
                              ) : diffRes && diffRes.available === false ? (
                                <span className="anima-diff-line msg meta">{diffRes.note ?? t('snapshotUnavailable')}</span>
                              ) : diffRes && diffRes.diff ? (
                                renderUnifiedDiffLines(diffRes.diff)
                              ) : (
                                <span className="anima-diff-line msg meta">{t('snapshotNoDiff')}</span>
                              )}
                            </pre>
                          </div>
                        )}
                      </div>
                    );
                  };

                  if (!group.isTurnGroup || !group.turnId) {
                    return renderCard(group.items[0]);
                  }

                  const turnId = group.turnId;
                  const isTurnOpen = group.key in toggledTurnKeys ? toggledTurnKeys[group.key] : group.key === firstTurnGroupKey;
                  const isNoteOpen = Boolean(expandedNoteKeys[group.key]);
                  const canLocate = Boolean(turnAnchorMapRef.current.get(turnId)?.deref()?.isConnected);
                  const isConfirmingTurn = confirmRestoreTurnId === turnId;
                  const isRestoringTurn = restoringTurnId === turnId;
                  const turnTitle =
                    group.turnRound !== undefined
                      ? t('snapshotTurnLabel', { round: group.turnRound })
                      : t('snapshotTurnUnnumbered');

                  return (
                    <div key={group.key} className="anima-turn-group">
                      <div
                        className="anima-turn-head"
                        onClick={() =>
                          setToggledTurnKeys(prev => ({ ...prev, [group.key]: !isTurnOpen }))
                        }
                      >
                        <div style={{ minWidth: 0, flex: 1 }}>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                            <span style={{ fontSize: 11, color: 'var(--anima-text-muted)' }}>
                              {isTurnOpen ? '▾' : '▸'}
                            </span>
                            <span className="anima-badge builtin">{turnTitle}</span>
                            <span className="anima-muted" style={{ fontSize: 11 }}>
                              {t('snapshotTurnFiles', { count: group.fileCount })}
                            </span>
                            <span style={{ fontSize: 11 }}>
                              <span className="anima-stat-add">+{group.totalAdded}</span>{' '}
                              <span className="anima-stat-del">-{group.totalRemoved}</span>
                            </span>
                            <span
                              className="anima-muted"
                              style={{ fontSize: 11 }}
                              title={formatAbsoluteTime(group.latestTimestampMs)}
                            >
                              {formatRelativeTime(group.latestTimestampMs)}
                            </span>
                          </div>
                          {group.turnSummary && (
                            <div
                              className={`anima-turn-note${isNoteOpen ? ' expanded' : ''}`}
                              title={group.turnSummary}
                              onClick={e => {
                                e.stopPropagation();
                                setExpandedNoteKeys(prev => ({ ...prev, [group.key]: !isNoteOpen }));
                              }}
                            >
                              {isNoteOpen ? group.turnSummary : formatSummaryPreview(group.turnSummary, 20)}
                            </div>
                          )}
                        </div>
                        <span style={{ display: 'flex', gap: 4, flexShrink: 0 }}>
                          {canLocate && (
                            <button
                              className="anima-btn"
                              style={{ padding: '2px 7px', fontSize: 11 }}
                              onClick={e => {
                                e.stopPropagation();
                                handleLocateTurn(turnId);
                              }}
                            >
                              {t('snapshotLocateTurn')}
                            </button>
                          )}
                          {!snapFilter.trim() && (
                            <button
                              className="anima-btn danger"
                              style={{ padding: '2px 7px', fontSize: 11 }}
                              disabled={group.restorableCount === 0 || isRestoringTurn}
                              onClick={e => {
                                e.stopPropagation();
                                setConfirmRestoreTurnId(isConfirmingTurn ? null : turnId);
                              }}
                            >
                              {isRestoringTurn ? t('snapshotRestoring') : t('snapshotRestoreTurn')}
                            </button>
                          )}
                        </span>
                      </div>

                      {isConfirmingTurn && !snapFilter.trim() && (
                        <div className="anima-snap-confirm" style={{ margin: '0 8px 8px' }}>
                          <span className="anima-warn-text">
                            {t('snapshotConfirmRestoreTurn', { count: group.fileCount })}
                          </span>
                          <span style={{ display: 'flex', gap: 6 }}>
                            <button
                              className="anima-btn danger"
                              disabled={isRestoringTurn}
                              onClick={() => void handleRestoreTurn(turnId)}
                            >
                              {t('snapshotConfirmYes')}
                            </button>
                            <button
                              className="anima-btn"
                              onClick={() => setConfirmRestoreTurnId(null)}
                            >
                              {t('snapshotCancel')}
                            </button>
                          </span>
                        </div>
                      )}

                      {isTurnOpen && (
                        <div className="anima-turn-body">
                          {group.items.map(renderCard)}
                        </div>
                      )}
                    </div>
                  );
                  });
                })()}

                {turnGroups.length > snapVisibleGroups && (
                  <button
                    className="anima-btn"
                    style={{ width: '100%', marginTop: 4 }}
                    onClick={() => setSnapVisibleGroups(n => n + 20)}
                  >
                    {t('snapshotShowMore', {
                      shown: Math.min(snapVisibleGroups, turnGroups.length),
                      total: turnGroups.length,
                      items: filteredSnapshots.length,
                    })}
                  </button>
                )}
              </>
            )}
          </>
        )}

        {tab === 'settings' && (
          <div className="anima-card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            {/* Versions first: it is the first thing to check when something
                looks stale, and the fix differs per side. */}
            <div className={`anima-subbox${versionMismatch ? ' mismatch' : ''}`}>
              <div className="anima-group-title" style={{ marginBottom: 6 }}>
                <span>{t('versionsTitle')}</span>
              </div>
              <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 12 }}>
                <span className="anima-muted">{t('versionBridge')}</span>
                <strong>v{extVersion}</strong>
              </div>
              <div
                style={{
                  display: 'flex',
                  justifyContent: 'space-between',
                  fontSize: 12,
                  marginTop: 3,
                }}
              >
                <span className="anima-muted">{t('versionDaemon')}</span>
                <strong className={snapshot.daemonVersion ? undefined : 'anima-muted'}>
                  {snapshot.daemonVersion ? `v${snapshot.daemonVersion}` : t('versionUnknown')}
                </strong>
              </div>
              <div
                className={versionMismatch ? 'anima-warn-text' : 'anima-muted'}
                style={{
                  marginTop: 6,
                  fontSize: 11,
                }}
              >
                {versionMismatch
                  ? t('versionMismatch', {
                      bridge: extVersion,
                      daemon: snapshot.daemonVersion ?? '?',
                    })
                  : snapshot.daemonVersion
                    ? t('versionsInSync')
                    : t('versionsDisconnected')}
              </div>
              {versionMismatch && (
                <div className="anima-muted" style={{ marginTop: 4, fontSize: 11 }}>
                  {t('versionsReloadHint')}
                </div>
              )}
            </div>

            <label style={{ fontSize: 12 }}>
              {t('transport')}
              <select
                className="anima-input"
                style={{ marginTop: 4 }}
                value={settings.transport}
                onChange={e => {
                  const transport = e.target.value as 'websocket' | 'sse';
                  const serverUrl =
                    transport === 'websocket'
                      ? 'ws://127.0.0.1:3006/ws'
                      : 'http://127.0.0.1:3006/sse';
                  setSettings(s => ({ ...s, transport, serverUrl }));
                }}
              >
                <option value="websocket">{t('transportWs')}</option>
                <option value="sse">{t('transportSse')}</option>
              </select>
            </label>

            <label style={{ fontSize: 12 }}>
              {t('endpointUri')}
              <input
                className="anima-input"
                style={{ marginTop: 4 }}
                value={settings.serverUrl}
                onChange={e => setSettings(s => ({ ...s, serverUrl: e.target.value }))}
              />
            </label>

            <label style={{ fontSize: 12 }}>
              {t('authToken')}
              <input
                className="anima-input"
                type="password"
                style={{ marginTop: 4 }}
                placeholder={t('authTokenPlaceholder')}
                value={settings.authToken}
                onChange={e => setSettings(s => ({ ...s, authToken: e.target.value }))}
              />
            </label>

            <label style={{ fontSize: 12 }}>
              {t('language')}
              <select
                className="anima-input"
                style={{ marginTop: 4 }}
                value={settings.language}
                onChange={e =>
                  persistSettings({ language: e.target.value as LanguagePreference })
                }
              >
                {LANGUAGE_OPTIONS.map(opt => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </label>

            <label style={{ fontSize: 12 }}>
              {t('theme')}
              <select
                className="anima-input"
                style={{ marginTop: 4 }}
                value={settings.theme}
                onChange={e =>
                  persistSettings({ theme: e.target.value as ThemePreference })
                }
              >
                <option value="light">{t('themeLight')}</option>
                <option value="dark">{t('themeDark')}</option>
                <option value="auto">{t('themeAuto')}</option>
              </select>
            </label>

            <div className={`anima-card-auto${isFullAuto ? ' active' : ''}`}>
              <div className="anima-group-title anima-auto-title" style={{ marginBottom: 4 }}>
                <span>{t('fullAutoTitle')}</span>
              </div>
              <div className="anima-secondary" style={{ fontSize: 11, marginBottom: 6 }}>
                {isFullAuto ? t('fullAutoActive') : t('fullAutoDesc')}
              </div>
              {isFullAuto ? (
                <button
                  className="anima-btn"
                  onClick={() => {
                    persistSettings({
                      approvalMode: 'countdown',
                      autoExecute: false,
                      confirmHighRisk: true,
                    });
                    showToast(t('toastFullAutoDisabled'));
                  }}
                >
                  {t('fullAutoDisable')}
                </button>
              ) : (
                <button className="anima-btn primary" onClick={enableFullAuto}>
                  {t('fullAutoEnable')}
                </button>
              )}
            </div>

            <label style={{ fontSize: 12 }}>
              {t('approvalMode')}
              <select
                className="anima-input"
                style={{ marginTop: 4 }}
                value={settings.approvalMode}
                onChange={e => {
                  const approvalMode = e.target.value as ApprovalMode;
                  const next = persistSettings({
                    approvalMode,
                    autoExecute: approvalMode === 'instant',
                  });
                  flushPendingCallsWithPolicy(next);
                }}
              >
                <option value="manual">{t('modeManual')}</option>
                <option value="countdown">{t('modeCountdown')}</option>
                <option value="instant">{t('modeInstant')}</option>
              </select>
            </label>

            {settings.approvalMode !== 'manual' && settings.confirmHighRisk && (
              <div className="anima-hint-warn">
                <div>{t('highRiskStillBlockedHint')}</div>
                <button
                  className="anima-btn"
                  style={{ marginTop: 6 }}
                  onClick={() => {
                    const next = persistSettings({ confirmHighRisk: false });
                    flushPendingCallsWithPolicy(next);
                  }}
                >
                  {t('disableHighRiskGuard')}
                </button>
              </div>
            )}

            {settings.approvalMode === 'countdown' && (
              <>
                <label style={{ fontSize: 12 }}>
                  {t('countdownMs')}
                  <input
                    className="anima-input"
                    type="number"
                    min={MIN_COUNTDOWN_MS}
                    max={MAX_COUNTDOWN_MS}
                    step={500}
                    style={{ marginTop: 4 }}
                    value={settings.countdownMs}
                    onChange={e =>
                      persistSettings({
                        countdownMs: clampCountdownMs(
                          e.target.value,
                          DEFAULT_BRIDGE_SETTINGS.countdownMs,
                        ),
                      })
                    }
                  />
                </label>

                {!settings.confirmHighRisk && (
                  <label style={{ fontSize: 12 }}>
                    {t('highRiskCountdownMs')}
                    <input
                      className="anima-input"
                      type="number"
                      min={MIN_COUNTDOWN_MS}
                      max={MAX_COUNTDOWN_MS}
                      step={1000}
                      style={{ marginTop: 4 }}
                      value={settings.highRiskCountdownMs}
                      onChange={e =>
                        persistSettings({
                          highRiskCountdownMs: clampCountdownMs(
                            e.target.value,
                            DEFAULT_BRIDGE_SETTINGS.highRiskCountdownMs,
                          ),
                        })
                      }
                    />
                  </label>
                )}

                <label className="anima-toggle">
                  <span>{t('skipReadOnly')}</span>
                  <input
                    type="checkbox"
                    checked={settings.readOnlyInstant}
                    onChange={e => {
                      const next = persistSettings({ readOnlyInstant: e.target.checked });
                      flushPendingCallsWithPolicy(next);
                    }}
                  />
                </label>
              </>
            )}

            <label style={{ fontSize: 12 }}>
              {t('maxAutoRounds')}
              <input
                className="anima-input"
                type="number"
                min={0}
                max={1000}
                step={1}
                style={{ marginTop: 4 }}
                value={settings.maxAutoRounds}
                onChange={e =>
                  persistSettings({
                    maxAutoRounds: clampMaxAutoRounds(e.target.value),
                  })
                }
              />
              <div className="anima-muted" style={{ marginTop: 3, fontSize: 11 }}>
                {t('maxAutoRoundsHint')}
                {brakeOn && (
                  <>
                    {' '}
                    <strong>
                      {t('autoRoundsBadge', {
                        used: autoRounds.used,
                        limit: settings.maxAutoRounds,
                      })}
                    </strong>
                  </>
                )}
              </div>
            </label>

            <label className="anima-toggle">
              <span>{t('requireHighRisk')}</span>
              <input
                type="checkbox"
                checked={settings.confirmHighRisk}
                onChange={e => {
                  const next = persistSettings({ confirmHighRisk: e.target.checked });
                  flushPendingCallsWithPolicy(next);
                }}
              />
            </label>

            <label className="anima-toggle">
              <span>{t('autoInsert')}</span>
              <input
                type="checkbox"
                checked={settings.autoInsert}
                onChange={e => persistSettings({ autoInsert: e.target.checked })}
              />
            </label>

            <label className="anima-toggle">
              <span>{t('autoSend')}</span>
              <input
                type="checkbox"
                checked={settings.autoSend}
                onChange={e => persistSettings({ autoSend: e.target.checked })}
              />
            </label>

            <label className="anima-toggle">
              <span>{t('showInlineChip')}</span>
              <input
                type="checkbox"
                checked={settings.showInlineChip}
                onChange={e => persistSettings({ showInlineChip: e.target.checked })}
              />
            </label>

            <label className="anima-toggle">
              <span>{t('autoAttachLarge')}</span>
              <input
                type="checkbox"
                checked={settings.autoAttachLargeResults}
                onChange={e =>
                  persistSettings({ autoAttachLargeResults: e.target.checked })
                }
              />
            </label>

            {settings.autoAttachLargeResults && (
              <label style={{ fontSize: 12 }}>
                {t('attachmentThreshold')}
                <input
                  className="anima-input"
                  type="number"
                  min={2000}
                  step={1000}
                  style={{ marginTop: 4 }}
                  value={settings.largeResultThreshold}
                  onChange={e =>
                    persistSettings({
                      largeResultThreshold: Math.max(2000, Number(e.target.value) || 12000),
                    })
                  }
                />
              </label>
            )}

            <label className="anima-toggle">
              <span>{t('deferLargeUpstreams')}</span>
              <input
                type="checkbox"
                checked={settings.deferLargeUpstreams}
                onChange={e => persistSettings({ deferLargeUpstreams: e.target.checked })}
              />
            </label>

            <label className="anima-toggle">
              <span>{t('enableProjectRules')}</span>
              <input
                type="checkbox"
                checked={settings.enableProjectRules}
                onChange={e => persistSettings({ enableProjectRules: e.target.checked })}
              />
            </label>

            {settings.enableProjectRules && (
              <div
                style={{
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 6,
                  padding: '6px 8px',
                  borderRadius: 6,
                  border: '1px solid var(--anima-border)',
                  fontSize: 11,
                }}
              >
                <div style={{ display: 'flex', flexWrap: 'wrap', gap: '6px 10px' }}>
                  {PROJECT_RULE_FILE_OPTIONS.map(fileName => (
                    <label
                      key={fileName}
                      style={{
                        display: 'inline-flex',
                        alignItems: 'center',
                        gap: 4,
                        cursor: 'pointer',
                      }}
                    >
                      <input
                        type="checkbox"
                        checked={settings.projectRuleFiles.includes(fileName)}
                        onChange={e => handleToggleProjectRuleFile(fileName, e.target.checked)}
                      />
                      <span>{fileName}</span>
                    </label>
                  ))}
                </div>
                {snapshot.status === 'connected' && (
                  <div style={{ opacity: 0.72 }}>
                    {projectContext?.rules && projectContext.rules.length > 0
                      ? `${t('projectRulesMatched')}: ${projectContext.rules.map(r => r.name).join(', ')}`
                      : t('projectRulesNone')}
                  </div>
                )}
              </div>
            )}

            <label className="anima-toggle">
              <span>{t('bm25Routing')}</span>
              <input
                type="checkbox"
                checked={settings.bm25Routing}
                onChange={e => persistSettings({ bm25Routing: e.target.checked })}
              />
            </label>

            {settings.bm25Routing && (
              <label style={{ fontSize: 12 }}>
                {t('bm25TopK')}
                <input
                  className="anima-input"
                  type="number"
                  min={3}
                  max={50}
                  style={{ marginTop: 4 }}
                  value={settings.bm25TopK}
                  onChange={e =>
                    persistSettings({ bm25TopK: Math.max(3, Number(e.target.value) || 15) })
                  }
                />
              </label>
            )}

            {snapshot.status === 'connected' && daemonSnapCfg ? (
              <>
                <label className="anima-toggle">
                  <span>{t('snapshotsEnabledToggle')}</span>
                  <input
                    type="checkbox"
                    disabled={savingSnapCfg}
                    checked={daemonSnapCfg.enabled}
                    onChange={e =>
                      void handleUpdateDaemonSnapCfg({ enabled: e.target.checked })
                    }
                  />
                </label>
                {daemonSnapCfg.enabled && (
                  <label className="anima-toggle">
                    <span>{t('execSnapshotsToggle')}</span>
                    <input
                      type="checkbox"
                      disabled={savingSnapCfg}
                      checked={daemonSnapCfg.snapshot_exec_command}
                      onChange={e =>
                        void handleUpdateDaemonSnapCfg({
                          snapshot_exec_command: e.target.checked,
                        })
                      }
                    />
                  </label>
                )}
              </>
            ) : (
              <div style={{ fontSize: 11, opacity: 0.7 }}>
                {t('snapshotsConfigDisconnected')}
              </div>
            )}

            <label style={{ fontSize: 12 }}>
              {t('customInstructionsLabel')}
              <textarea
                className="anima-input"
                rows={5}
                style={{ marginTop: 4, resize: 'vertical', fontFamily: 'inherit', lineHeight: 1.4 }}
                placeholder={t('customInstructionsPlaceholder')}
                value={settings.customInstructions}
                onChange={e => persistSettings({ customInstructions: e.target.value })}
              />
            </label>

            <label style={{ fontSize: 12 }}>
              {t('customInstructionsEveryLabel')}
              <input
                className="anima-input"
                type="number"
                min={0}
                max={100}
                style={{ marginTop: 4 }}
                value={settings.customInstructionsEveryNRounds}
                onChange={e =>
                  persistSettings({
                    customInstructionsEveryNRounds: Math.max(
                      0,
                      Math.min(100, Math.floor(Number(e.target.value) || 0)),
                    ),
                  })
                }
              />
            </label>

            <div style={{ display: 'flex', gap: 8, marginTop: 6 }}>
              <button
                className="anima-btn primary"
                style={{ flex: 1 }}
                onClick={async () => {
                  await sendRuntime({ type: 'ANIMA_RECONNECT', settings });
                  showToast(t('toastSaved'));
                }}
              >
                {t('saveReconnect')}
              </button>
              <button
                className="anima-btn"
                onClick={() => void sendRuntime({ type: 'ANIMA_DISCONNECT' })}
              >
                {t('disconnect')}
              </button>
            </div>
          </div>
        )}
      </div>

      {snapshot.status === 'connected' && (
        <div
          style={{
            display: 'flex',
            gap: 6,
            padding: '6px 12px 0',
          }}
        >
          <button
            className="anima-btn"
            style={{ flex: 1, fontSize: 11, padding: '4px 6px' }}
            onClick={() => void handleInsertSessionPrompt('progress')}
          >
            {t('sessionSaveProgress')}
            {projectContext?.session?.progress_count
              ? ` (${projectContext.session.progress_count})`
              : ''}
          </button>
          <button
            className="anima-btn"
            style={{ flex: 1, fontSize: 11, padding: '4px 6px' }}
            onClick={() => void handleInsertSessionPrompt('summarize')}
          >
            {t('sessionSummarize')}
          </button>
          <button
            className="anima-btn"
            style={{
              flex: 1,
              fontSize: 11,
              padding: '4px 6px',
              ...(projectContext?.session?.has_summary
                ? {
                    borderColor: 'var(--anima-fab-border)',
                    color: 'var(--anima-tab-active-text)',
                    background: 'var(--anima-tab-active-bg)',
                  }
                : {}),
            }}
            title={
              projectContext?.session?.has_summary
                ? [
                    projectContext.session.summary_updated_at,
                    projectContext.session.summary_title,
                  ]
                    .filter(Boolean)
                    .join(' | ')
                : undefined
            }
            onClick={() => void handleInsertSessionPrompt('resume')}
          >
            {t('sessionResume')}
          </button>
        </div>
      )}

      <div className="anima-footer">
        <button className="anima-btn primary" style={{ flex: 1 }} onClick={() => void handleInsertInstructions()}>
          {t('insertTools')} ({enabledTools.size})
        </button>
        {settings.customInstructions.trim().length > 0 && (
          <button
            className="anima-btn"
            onClick={() => void handleInsertCustomRules()}
          >
            {t('insertCustomRules')}
          </button>
        )}
        <button
          className="anima-btn"
          onClick={() => void sendRuntime({ type: 'ANIMA_RECONNECT' })}
        >
          {t('reconnect')}
        </button>
      </div>
    </div>
  );
};
