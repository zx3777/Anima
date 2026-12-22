import type { PendingGrant } from '../shared/types.ts';
import { bridgeVersion, readServerInfo, type McpServerInfo } from '../shared/version.ts';

export interface McpToolDef {
  name: string;
  description?: string;
  inputSchema?: Record<string, unknown>;
}

export interface McpCallResult {
  content: Array<{ type: string; text?: string }>;
  isError?: boolean;
}

export interface McpTransportClient {
  connect(): Promise<void>;
  listTools(): Promise<McpToolDef[]>;
  callTool(
    name: string,
    args: Record<string, unknown>,
    timeoutMs?: number,
    meta?: Record<string, unknown>,
  ): Promise<McpCallResult>;
  ping(timeoutMs?: number): Promise<void>;
  close(): void;
  isOpen(): boolean;
  /** Daemon identity from the handshake, or null before one has completed. */
  getServerInfo(): McpServerInfo | null;
}

interface PendingRpc {
  resolve: (result: unknown) => void;
  reject: (err: Error) => void;
  timer: ReturnType<typeof setTimeout>;
}

export function appendAuthTokenToUrl(rawUrl: string, token?: string): string {
  const trimmed = token?.trim();
  if (!trimmed) return rawUrl;
  const u = new URL(rawUrl);
  if (!u.searchParams.has('token')) {
    u.searchParams.set('token', trimmed);
  }
  return u.toString();
}

export class AnimaWsClient implements McpTransportClient {
  private ws: WebSocket | null = null;
  private nextId = 1;
  private pending = new Map<number, PendingRpc>();
  private open = false;
  private url: string;
  private onToolsChanged?: () => void;
  private onGrantEvent?: (method: string, grant: PendingGrant) => void;
  private onDisconnected?: (reason: string) => void;
  private serverInfo: McpServerInfo | null = null;

  constructor(
    url: string,
    opts?: {
      authToken?: string;
      onToolsChanged?: () => void;
      onGrantEvent?: (method: string, grant: PendingGrant) => void;
      onDisconnected?: (reason: string) => void;
    },
  ) {
    this.url = appendAuthTokenToUrl(url, opts?.authToken);
    this.onToolsChanged = opts?.onToolsChanged;
    this.onGrantEvent = opts?.onGrantEvent;
    this.onDisconnected = opts?.onDisconnected;
  }

  isOpen(): boolean {
    return this.open && this.ws?.readyState === WebSocket.OPEN;
  }

  async connect(): Promise<void> {
    if (this.isOpen()) return;

    await new Promise<void>((resolve, reject) => {
      const ws = new WebSocket(this.url, ['mcp-v1']);
      this.ws = ws;
      let settled = false;

      const connectTimer = setTimeout(() => {
        if (!settled) {
          settled = true;
          try {
            ws.close();
          } catch {}
          reject(new Error(`WebSocket connection timeout (${this.url})`));
        }
      }, 8000);

      ws.onopen = () => {
        clearTimeout(connectTimer);
        this.open = true;
        if (!settled) {
          settled = true;
          resolve();
        }
      };

      ws.onerror = () => {
        clearTimeout(connectTimer);
        this.open = false;
        if (!settled) {
          settled = true;
          reject(new Error(`Failed to connect WebSocket to ${this.url}`));
        }
      };

      ws.onclose = evt => {
        clearTimeout(connectTimer);
        const wasOpen = this.open;
        this.open = false;
        this.rejectAllPending(new Error(`WebSocket closed (${evt.code})`));
        if (!settled) {
          settled = true;
          reject(new Error(`WebSocket closed before handshake (${evt.code})`));
        } else if (wasOpen) {
          this.onDisconnected?.(`WebSocket closed (${evt.code})`);
        }
      };

      ws.onmessage = evt => {
        this.handleIncoming(String(evt.data));
      };
    });

    const initialized = await this.request(
      'initialize',
      {
        protocolVersion: '2024-11-05',
        capabilities: {},
        clientInfo: { name: 'anima-bridge', version: bridgeVersion() },
      },
      8000,
    );
    this.serverInfo = readServerInfo(initialized);

    this.sendRaw({ jsonrpc: '2.0', method: 'notifications/initialized' });
  }

  getServerInfo(): McpServerInfo | null {
    return this.serverInfo;
  }

  async listTools(): Promise<McpToolDef[]> {
    const res = (await this.request('tools/list', {}, 15000)) as { tools?: McpToolDef[] };
    return Array.isArray(res?.tools) ? res.tools : [];
  }

  async callTool(
    name: string,
    args: Record<string, unknown>,
    timeoutMs = 120000,
    meta?: Record<string, unknown>,
  ): Promise<McpCallResult> {
    const params: Record<string, unknown> = { name, arguments: args };
    if (meta && Object.keys(meta).length > 0) {
      params._meta = meta;
    }
    const res = (await this.request('tools/call', params, timeoutMs)) as McpCallResult;
    return res ?? { content: [], isError: false };
  }

  async ping(timeoutMs = 5000): Promise<void> {
    await this.request('ping', {}, timeoutMs);
  }

  close(): void {
    this.open = false;
    this.rejectAllPending(new Error('Client closed'));
    if (this.ws) {
      try {
        this.ws.close(1000, 'Normal closure');
      } catch {}
      this.ws = null;
    }
  }

  private sendRaw(payload: unknown): void {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      throw new Error('WebSocket is not open');
    }
    this.ws.send(JSON.stringify(payload));
  }

  private request(method: string, params: Record<string, unknown>, timeoutMs: number): Promise<unknown> {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`MCP request '${method}' timed out after ${timeoutMs}ms`));
      }, timeoutMs);

      this.pending.set(id, { resolve, reject, timer });
      try {
        this.sendRaw({ jsonrpc: '2.0', id, method, params });
      } catch (err) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(err instanceof Error ? err : new Error(String(err)));
      }
    });
  }

  private handleIncoming(raw: string): void {
    let msg: any;
    try {
      msg = JSON.parse(raw);
    } catch {
      return;
    }

    if (msg?.method === 'notifications/tools/list_changed') {
      this.onToolsChanged?.();
      return;
    }

    if (
      (msg?.method === 'notifications/anima/grant_requested' ||
        msg?.method === 'notifications/anima/grant_resolved') &&
      msg?.params
    ) {
      this.onGrantEvent?.(msg.method, msg.params as PendingGrant);
      return;
    }

    if (typeof msg?.id === 'number' && this.pending.has(msg.id)) {
      const entry = this.pending.get(msg.id)!;
      this.pending.delete(msg.id);
      clearTimeout(entry.timer);
      if (msg.error) {
        entry.reject(new Error(msg.error.message ?? `RPC error ${msg.error.code}`));
      } else {
        entry.resolve(msg.result);
      }
    }
  }

  private rejectAllPending(err: Error): void {
    for (const [id, entry] of this.pending.entries()) {
      clearTimeout(entry.timer);
      entry.reject(err);
      this.pending.delete(id);
    }
  }
}
