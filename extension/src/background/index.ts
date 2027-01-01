import { AnimaSseClient } from '../mcp/sseClient.ts';
import { AnimaWsClient, appendAuthTokenToUrl, type McpTransportClient } from '../mcp/wsClient.ts';
import { migrateBridgeSettings } from '../shared/settings.ts';
import { resolveToolEnablement } from '../shared/toolEnablement.ts';
import {
  DEFAULT_BRIDGE_SETTINGS,
  type AnimaTool,
  type AuditEntry,
  type SnapshotDiffResponse,
  type SnapshotRecord,
  type SnapshotRestoreResponse,
  type SnapshotTurnRestoreResponse,
  type BridgeSettings,
  type DaemonSnapshot,
  type GrantApprovalResult,
  type PendingGrant,
  type RuntimeBroadcast,
  type RuntimeRequest,
  type ToolCounts,
} from '../shared/types.ts';

const SETTINGS_KEY = 'anima.bridge.settings';
const ENABLED_TOOLS_KEY = 'anima.bridge.enabledTools';
const KNOWN_TOOLS_KEY = 'anima.bridge.knownTools';
const KEEPALIVE_ALARM = 'anima-sw-keepalive';
const DEFAULT_TOOL_RPC_TIMEOUT_MS = 120_000;
const TOOL_RPC_TIMEOUT_BUFFER_MS = 30_000;
const MAX_JS_TIMER_MS = 2_147_483_647;

let settings: BridgeSettings = { ...DEFAULT_BRIDGE_SETTINGS };
let client: McpTransportClient | null = null;
let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
let refreshInFlight: Promise<void> | null = null;

let snapshot: DaemonSnapshot = {
  status: 'disconnected',
  serverUrl: DEFAULT_BRIDGE_SETTINGS.serverUrl,
  transport: DEFAULT_BRIDGE_SETTINGS.transport,
  tools: [],
  counts: { total: 0, builtin: 0, forged: 0, upstream: 0 },
  hotLoadedNames: [],
  pendingGrants: [],
};

function readPositiveNumber(value: unknown): number {
  return typeof value === 'number' && Number.isFinite(value) && value > 0
    ? Math.trunc(value)
    : 0;
}

function resolveToolRpcTimeoutMs(
  toolName: string,
  args: Record<string, unknown> | undefined,
): number {
  const toolDef = snapshot.tools.find(t => t.name === toolName);
  const props = toolDef?.inputSchema?.properties;
  const timeoutProp =
    props && typeof props === 'object'
      ? (props as Record<string, unknown>).timeout_ms
      : undefined;
  const schemaMaxMs =
    timeoutProp && typeof timeoutProp === 'object'
      ? readPositiveNumber((timeoutProp as Record<string, unknown>).maximum)
      : 0;
  const requestedMs = readPositiveNumber(args?.timeout_ms);
  const effectiveMs = schemaMaxMs > 0 ? schemaMaxMs : requestedMs;
  const baseMs = Math.max(DEFAULT_TOOL_RPC_TIMEOUT_MS, effectiveMs);
  return Math.min(baseMs + TOOL_RPC_TIMEOUT_BUFFER_MS, MAX_JS_TIMER_MS);
}

function computeHttpBaseUrl(transportUrl: string): string {
  const u = new URL(transportUrl);
  u.protocol = u.protocol === 'wss:' || u.protocol === 'https:' ? 'https:' : 'http:';
  u.pathname = '';
  u.search = '';
  return u.toString().replace(/\/$/, '');
}

function authHeaders(extra?: Record<string, string>): Record<string, string> {
  const headers: Record<string, string> = { ...(extra ?? {}) };
  if (settings.authToken.trim()) {
    headers.Authorization = `Bearer ${settings.authToken.trim()}`;
  }
  return headers;
}

async function daemonFetch(pathAndQuery: string, init?: RequestInit): Promise<Response> {
  const base = computeHttpBaseUrl(settings.serverUrl);
  const url = appendAuthTokenToUrl(`${base}${pathAndQuery}`, settings.authToken);
  return fetch(url, {
    ...init,
    headers: authHeaders(init?.headers as Record<string, string> | undefined),
  });
}

async function loadSettings(): Promise<BridgeSettings> {
  try {
    const stored = await chrome.storage.local.get(SETTINGS_KEY);
    if (stored[SETTINGS_KEY] && typeof stored[SETTINGS_KEY] === 'object') {
      settings = migrateBridgeSettings(stored[SETTINGS_KEY]);
    }
  } catch {
    // Fallback to defaults
  }
  return settings;
}

async function saveSettings(patch: Partial<BridgeSettings>): Promise<BridgeSettings> {
  settings = migrateBridgeSettings({ ...settings, ...patch });
  await chrome.storage.local.set({ [SETTINGS_KEY]: settings });
  await broadcastMessage({ type: 'ANIMA_SETTINGS_UPDATED', settings });
  return settings;
}

async function restoreOpenChatTabs(): Promise<void> {
  for (const { matches, js } of chrome.runtime.getManifest().content_scripts ?? []) {
    if (!matches?.length || !js?.length) continue;
    const tabs = await chrome.tabs.query({ url: matches });
    await Promise.allSettled(tabs.flatMap(tab =>
      tab.id === undefined ? [] : [chrome.scripting.executeScript({
        target: { tabId: tab.id },
        files: js,
      })],
    ));
  }
}

async function broadcastMessage(msg: RuntimeBroadcast): Promise<void> {
  try {
    await chrome.runtime.sendMessage(msg);
  } catch {
    // No popup listening
  }
  try {
    const tabs = await chrome.tabs.query({});
    await Promise.allSettled(
      tabs
        .filter(t => typeof t.id === 'number')
        .map(t => chrome.tabs.sendMessage(t.id!, msg).catch(() => {})),
    );
  } catch {
    // Ignore tab query errors
  }
}

async function broadcastSnapshot(): Promise<void> {
  await broadcastMessage({ type: 'ANIMA_STATE_UPDATED', snapshot });
}

async function fetchPendingGrants(): Promise<PendingGrant[]> {
  try {
    const res = await daemonFetch('/api/grants');
    if (!res.ok) return snapshot.pendingGrants;
    const data = (await res.json()) as { pending?: PendingGrant[] };
    return Array.isArray(data.pending) ? data.pending : [];
  } catch {
    return snapshot.pendingGrants;
  }
}

async function fetchDetailedTools(): Promise<{ tools: AnimaTool[]; counts: ToolCounts }> {
  try {
    const res = await daemonFetch('/api/tools?include_code=true');
    if (res.ok) {
      const data = (await res.json()) as { tools?: AnimaTool[]; counts?: ToolCounts };
      if (Array.isArray(data.tools)) {
        const counts = data.counts ?? {
          total: data.tools.length,
          builtin: data.tools.filter(t => t.origin === 'builtin').length,
          forged: data.tools.filter(t => t.origin === 'forged').length,
          upstream: data.tools.filter(t => t.origin === 'upstream').length,
        };
        return { tools: data.tools, counts };
      }
    }
  } catch {
    // Fallback to MCP tools/list below
  }

  if (!client || !client.isOpen()) {
    return { tools: [], counts: { total: 0, builtin: 0, forged: 0, upstream: 0 } };
  }

  const raw = await client.listTools();
  const tools: AnimaTool[] = raw.map(t => ({
    name: t.name,
    description: t.description ?? '',
    inputSchema: t.inputSchema ?? { type: 'object' },
    origin: t.name.includes('.') ? 'upstream' : 'builtin',
    ...(t.name.includes('.') ? { upstream_name: t.name.split('.')[0] } : {}),
  }));
  return {
    tools,
    counts: {
      total: tools.length,
      builtin: tools.filter(t => t.origin === 'builtin').length,
      forged: 0,
      upstream: tools.filter(t => t.origin === 'upstream').length,
    },
  };
}

async function applyToolEnablementSync(tools: AnimaTool[]): Promise<string[]> {
  const names = tools.map(t => t.name);
  const stored = await chrome.storage.local.get([ENABLED_TOOLS_KEY, KNOWN_TOOLS_KEY]);

  const storedEnabled = new Set<string>(
    Array.isArray(stored[ENABLED_TOOLS_KEY]) ? (stored[ENABLED_TOOLS_KEY] as string[]) : [],
  );
  const storedKnown = Array.isArray(stored[KNOWN_TOOLS_KEY])
    ? new Set<string>(stored[KNOWN_TOOLS_KEY] as string[])
    : null;

  const { enabled, known, newlyAdded } = resolveToolEnablement(storedEnabled, storedKnown, names);

  await chrome.storage.local.set({
    [ENABLED_TOOLS_KEY]: [...enabled],
    [KNOWN_TOOLS_KEY]: [...known],
  });

  return newlyAdded;
}

async function refreshTools(isHotReload = false): Promise<void> {
  if (refreshInFlight) return refreshInFlight;
  refreshInFlight = (async () => {
    try {
      const [{ tools, counts }, pendingGrants] = await Promise.all([
        fetchDetailedTools(),
        fetchPendingGrants(),
      ]);
      const newlyAdded = await applyToolEnablementSync(tools);
      snapshot = {
        ...snapshot,
        tools,
        counts,
        pendingGrants,
        hotLoadedNames: isHotReload && newlyAdded.length > 0 ? newlyAdded : snapshot.hotLoadedNames,
      };
      await broadcastSnapshot();
    } finally {
      refreshInFlight = null;
    }
  })();
  return refreshInFlight;
}

function handleGrantEvent(method: string, grant: PendingGrant): void {
  if (method === 'notifications/anima/grant_requested') {
    const exists = snapshot.pendingGrants.some(g => g.id === grant.id);
    const nextGrants = exists
      ? snapshot.pendingGrants.map(g => (g.id === grant.id ? grant : g))
      : [...snapshot.pendingGrants, grant];
    snapshot = { ...snapshot, pendingGrants: nextGrants };
    void broadcastSnapshot();
  } else if (method === 'notifications/anima/grant_resolved') {
    const nextGrants = snapshot.pendingGrants.filter(g => g.id !== grant.id);
    snapshot = { ...snapshot, pendingGrants: nextGrants };
    void broadcastSnapshot();
  }
}

function scheduleReconnect(): void {
  if (reconnectTimer) return;
  reconnectTimer = setTimeout(() => {
    reconnectTimer = null;
    void connectDaemon();
  }, 5000);
}

async function connectDaemon(): Promise<void> {
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }

  client?.close();
  client = null;

  snapshot = {
    ...snapshot,
    status: 'connecting',
    error: undefined,
    serverUrl: settings.serverUrl,
    transport: settings.transport,
  };
  await broadcastSnapshot();

  const onToolsChanged = () => {
    void refreshTools(true);
  };
  const onDisconnected = (reason: string) => {
    // Drop the version with the connection so the UI cannot keep showing a
    // daemon build that is no longer there.
    snapshot = { ...snapshot, status: 'disconnected', error: reason, daemonVersion: undefined };
    void broadcastSnapshot();
    scheduleReconnect();
  };

  const nextClient: McpTransportClient =
    settings.transport === 'sse'
      ? new AnimaSseClient(settings.serverUrl, {
          authToken: settings.authToken,
          onToolsChanged,
          onGrantEvent: handleGrantEvent,
          onDisconnected,
        })
      : new AnimaWsClient(settings.serverUrl, {
          authToken: settings.authToken,
          onToolsChanged,
          onGrantEvent: handleGrantEvent,
          onDisconnected,
        });

  try {
    await nextClient.connect();
    client = nextClient;
    snapshot = {
      ...snapshot,
      status: 'connected',
      error: undefined,
      serverUrl: settings.serverUrl,
      transport: settings.transport,
      // Taken from the handshake rather than a second /health round trip, and
      // left undefined by a daemon too old to report serverInfo.
      daemonVersion: nextClient.getServerInfo()?.version,
    };
    await refreshTools(false);
  } catch (err) {
    nextClient.close();
    client = null;
    snapshot = {
      ...snapshot,
      status: 'error',
      error: err instanceof Error ? err.message : String(err),
    };
    await broadcastSnapshot();
    scheduleReconnect();
  }
}

async function routeToolsViaDaemon(
  query: string,
  topK: number,
  alwaysInclude: string[],
): Promise<AnimaTool[]> {
  const res = await daemonFetch('/api/route-tools', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ query, top_k: topK, always_include: alwaysInclude }),
  });
  if (!res.ok) {
    throw new Error(`route-tools HTTP ${res.status}`);
  }
  const data = (await res.json()) as { tools?: AnimaTool[] };
  return Array.isArray(data.tools) ? data.tools : [];
}

async function handleMessage(msg: RuntimeRequest): Promise<unknown> {
  switch (msg.type) {
    case 'ANIMA_GET_STATE':
      return { ok: true, snapshot };

    case 'ANIMA_GET_SETTINGS':
      return { ok: true, settings };

    case 'ANIMA_SAVE_SETTINGS': {
      const updated = await saveSettings(msg.settings);
      return { ok: true, settings: updated };
    }

    case 'ANIMA_RECONNECT': {
      if (msg.settings) {
        await saveSettings(msg.settings);
      }
      await connectDaemon();
      return { ok: true, snapshot };
    }

    case 'ANIMA_DISCONNECT': {
      if (reconnectTimer) {
        clearTimeout(reconnectTimer);
        reconnectTimer = null;
      }
      client?.close();
      client = null;
      snapshot = { ...snapshot, status: 'disconnected', error: undefined };
      await broadcastSnapshot();
      return { ok: true, snapshot };
    }

    case 'ANIMA_REFRESH_TOOLS': {
      if (!client || !client.isOpen()) {
        await connectDaemon();
      } else {
        await refreshTools(false);
      }
      return { ok: true, snapshot };
    }

    case 'ANIMA_CALL_TOOL': {
      if (!client || !client.isOpen()) {
        await connectDaemon();
      }
      if (!client || !client.isOpen()) {
        throw new Error('Not connected to Anima daemon');
      }
      const meta = msg.turn ? { turn_id: msg.turn.turn_id, turn_round: msg.turn.turn_round } : undefined;
      const rpcTimeoutMs = resolveToolRpcTimeoutMs(msg.name, msg.arguments);
      const res = await client.callTool(msg.name, msg.arguments, rpcTimeoutMs, meta);
      const text = (res.content ?? [])
        .map(c => c.text ?? JSON.stringify(c))
        .join('\n');
      return { ok: true, text, isError: Boolean(res.isError) };
    }

    case 'ANIMA_ROUTE_TOOLS': {
      const routed = await routeToolsViaDaemon(msg.query, msg.topK, msg.alwaysInclude);
      return { ok: true, tools: routed };
    }

    case 'ANIMA_APPROVE_GRANT': {
      const res = await daemonFetch(`/api/grants/${encodeURIComponent(msg.id)}/approve`, {
        method: 'POST',
      });
      const data = (await res.json()) as GrantApprovalResult;
      if (!res.ok || !data.ok) {
        return { ok: false, error: data.error ?? `Approve HTTP ${res.status}` };
      }
      await refreshTools(true);
      return data;
    }

    case 'ANIMA_DENY_GRANT': {
      const res = await daemonFetch(`/api/grants/${encodeURIComponent(msg.id)}/deny`, {
        method: 'POST',
      });
      const data = (await res.json()) as { ok?: boolean; grant?: PendingGrant; error?: string };
      if (!res.ok || !data.ok) {
        return { ok: false, error: data.error ?? `Deny HTTP ${res.status}` };
      }
      snapshot = {
        ...snapshot,
        pendingGrants: snapshot.pendingGrants.filter(g => g.id !== msg.id),
      };
      await broadcastSnapshot();
      return { ok: true, grant: data.grant };
    }

    case 'ANIMA_GET_AUDIT': {
      const limit = msg.limit ?? 30;
      const res = await daemonFetch(`/api/audit?limit=${limit}`);
      if (!res.ok) {
        return { ok: false, error: `Audit HTTP ${res.status}` };
      }
      const data = (await res.json()) as { entries?: AuditEntry[] };
      return { ok: true, entries: data.entries ?? [] };
    }

    case 'ANIMA_LIST_SNAPSHOTS': {
      const params = new URLSearchParams();
      if (msg.limit !== undefined) params.set('limit', String(msg.limit));
      if (msg.path) params.set('path', msg.path);
      const qs = params.toString();
      const res = await daemonFetch(`/api/snapshots${qs ? `?${qs}` : ''}`);
      if (!res.ok) {
        return { ok: false, error: `Snapshots HTTP ${res.status}` };
      }
      const data = (await res.json()) as {
        ok?: boolean;
        snapshots?: SnapshotRecord[];
        total?: number;
        max_entries?: number;
        error?: string;
      };
      return {
        ok: true,
        snapshots: data.snapshots ?? [],
        total: data.total ?? data.snapshots?.length ?? 0,
        maxEntries: data.max_entries,
      };
    }

    case 'ANIMA_GET_SNAPSHOT_DIFF': {
      const mode = msg.mode ?? 'change';
      const res = await daemonFetch(
        `/api/snapshots/${encodeURIComponent(msg.id)}/diff?mode=${encodeURIComponent(mode)}`,
      );
      const data = (await res.json()) as SnapshotDiffResponse;
      if (!res.ok || !data.ok) {
        return { ok: false, error: data.error ?? `Diff HTTP ${res.status}` };
      }
      return data;
    }

    case 'ANIMA_RESTORE_SNAPSHOT': {
      const res = await daemonFetch(
        `/api/snapshots/${encodeURIComponent(msg.id)}/restore`,
        { method: 'POST' },
      );
      const data = (await res.json()) as SnapshotRestoreResponse;
      if (!res.ok || !data.ok) {
        return { ok: false, error: data.error ?? `Restore HTTP ${res.status}` };
      }
      return data;
    }

    case 'ANIMA_RESTORE_TURN': {
      const res = await daemonFetch(
        `/api/snapshots/turn/${encodeURIComponent(msg.turnId)}/restore`,
        { method: 'POST' },
      );
      const data = (await res.json()) as SnapshotTurnRestoreResponse;
      if (!res.ok || !data.ok) {
        return { ok: false, error: data.error ?? `Turn restore HTTP ${res.status}` };
      }
      return data;
    }

    case 'ANIMA_SET_TURN_SUMMARY': {
      const res = await daemonFetch(
        `/api/snapshots/turn/${encodeURIComponent(msg.turnId)}/summary`,
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ summary: msg.summary }),
        },
      );
      if (!res.ok) {
        return { ok: false, error: `Turn summary HTTP ${res.status}` };
      }
      const data = (await res.json()) as { ok?: boolean; updated?: number; error?: string };
      return { ok: Boolean(data.ok), updated: data.updated ?? 0 };
    }

    case 'ANIMA_CLEAR_SNAPSHOTS': {
      const res = await daemonFetch('/api/snapshots/clear', { method: 'POST' });
      const data = (await res.json()) as { ok?: boolean; cleared?: number; error?: string };
      if (!res.ok || !data.ok) {
        return { ok: false, error: data.error ?? `Clear snapshots HTTP ${res.status}` };
      }
      return { ok: true, cleared: data.cleared ?? 0 };
    }

    case 'ANIMA_GET_PROJECT_CONTEXT': {
      const params = new URLSearchParams();
      if (Array.isArray(msg.files) && msg.files.length > 0) {
        params.set('files', msg.files.join(','));
      }
      if (typeof msg.sessionId === 'string' && msg.sessionId.trim()) {
        params.set('session_id', msg.sessionId.trim());
      }
      const qs = params.toString() ? `?${params.toString()}` : '';
      const res = await daemonFetch(`/api/project-context${qs}`);
      if (!res.ok) {
        return { ok: false, error: `Project context HTTP ${res.status}` };
      }
      const data = (await res.json()) as Record<string, unknown>;
      return { ok: true, ...data };
    }

    case 'ANIMA_GET_SNAPSHOT_CONFIG': {
      const res = await daemonFetch('/api/config');
      if (!res.ok) {
        return { ok: false, error: `Config HTTP ${res.status}` };
      }
      const data = (await res.json()) as {
        snapshots?: { enabled?: boolean; snapshot_exec_command?: boolean };
      };
      return {
        ok: true,
        snapshots: {
          enabled: data.snapshots?.enabled ?? true,
          snapshot_exec_command: data.snapshots?.snapshot_exec_command ?? true,
        },
      };
    }

    case 'ANIMA_UPDATE_SNAPSHOT_CONFIG': {
      const res = await daemonFetch('/api/config/snapshots', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          enabled: msg.enabled,
          snapshot_exec_command: msg.snapshot_exec_command,
        }),
      });
      let data: {
        ok?: boolean;
        snapshots?: { enabled?: boolean; snapshot_exec_command?: boolean };
        error?: string;
      } = {};
      try {
        data = (await res.json()) as typeof data;
      } catch {
        // Non-JSON error response (e.g. 401/403 plain text)
      }
      if (!res.ok || !data.ok) {
        return { ok: false, error: data.error ?? `Update snapshot config HTTP ${res.status}` };
      }
      return {
        ok: true,
        snapshots: {
          enabled: data.snapshots?.enabled ?? true,
          snapshot_exec_command: data.snapshots?.snapshot_exec_command ?? true,
        },
      };
    }
  }
}

function restoreBridge(): void {
  void restoreOpenChatTabs().catch(error => console.warn('Anima could not restore chat tabs', error));
}

const runtime = chrome.runtime as typeof chrome.runtime & {
  onExtensionLoaded?: { addListener(listener: (details: { reason: string }) => void): void };
};
runtime.onInstalled.addListener(restoreBridge);
runtime.onExtensionLoaded?.addListener(({ reason }) => {
  if (reason === 'reload' || reason === 'enable') restoreBridge();
});

chrome.runtime.onMessage.addListener((msg: RuntimeRequest, sender, sendResponse) => {
  if (!msg || typeof msg.type !== 'string' || !msg.type.startsWith('ANIMA_')) {
    return false;
  }
  if (msg.type === 'ANIMA_RECONNECT' && sender.url === chrome.runtime.getURL('popup/index.html')) {
    restoreBridge();
  }
  void (async () => {
    try {
      await initialSettings;
      sendResponse(await handleMessage(msg));
    } catch (err) {
      sendResponse({ ok: false, error: err instanceof Error ? err.message : String(err) });
    }
  })();
  return true;
});

// Keepalive alarm prevents MV3 Service Worker dormancy from leaving stale sockets
chrome.alarms.create(KEEPALIVE_ALARM, { periodInMinutes: 0.4 });
chrome.alarms.onAlarm.addListener(alarm => {
  if (alarm.name !== KEEPALIVE_ALARM) return;
  void (async () => {
    await loadSettings();
    if (!client || !client.isOpen()) {
      await connectDaemon();
      return;
    }
    try {
      await client.ping(4000);
    } catch {
      await connectDaemon();
    }
  })();
});

const initialSettings = loadSettings();
void (async () => {
  await initialSettings;
  await connectDaemon();
})();
