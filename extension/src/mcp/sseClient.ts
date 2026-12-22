import type { PendingGrant } from '../shared/types.ts';
import { appendAuthTokenToUrl } from './wsClient.ts';
import type { McpCallResult, McpToolDef, McpTransportClient } from './wsClient.ts';
import { bridgeVersion, readServerInfo, type McpServerInfo } from '../shared/version.ts';

interface PendingRpc {
  resolve: (result: unknown) => void;
  reject: (err: Error) => void;
  timer: ReturnType<typeof setTimeout>;
}

export class AnimaSseClient implements McpTransportClient {
  private sseUrl: string;
  private authToken: string;
  private postUrl: string | null = null;
  private abortController: AbortController | null = null;
  private nextId = 1;
  private pending = new Map<number, PendingRpc>();
  private open = false;
  private onToolsChanged?: () => void;
  private onGrantEvent?: (method: string, grant: PendingGrant) => void;
  private serverInfo: McpServerInfo | null = null;
  private onDisconnected?: (reason: string) => void;

  constructor(
    url: string,
    opts?: {
      authToken?: string;
      onToolsChanged?: () => void;
      onGrantEvent?: (method: string, grant: PendingGrant) => void;
      onDisconnected?: (reason: string) => void;
    },
  ) {
    this.sseUrl = appendAuthTokenToUrl(url, opts?.authToken);
    this.authToken = opts?.authToken?.trim() ?? '';
    this.onToolsChanged = opts?.onToolsChanged;
    this.onGrantEvent = opts?.onGrantEvent;
    this.onDisconnected = opts?.onDisconnected;
  }

  isOpen(): boolean {
    return this.open && this.postUrl !== null;
  }

  async connect(): Promise<void> {
    if (this.isOpen()) return;
    this.abortController = new AbortController();

    const headers: Record<string, string> = { Accept: 'text/event-stream' };
    if (this.authToken) {
      headers.Authorization = `Bearer ${this.authToken}`;
    }

    const resp = await fetch(this.sseUrl, {
      method: 'GET',
      headers,
      signal: this.abortController.signal,
    });

    if (!resp.ok || !resp.body) {
      throw new Error(`SSE connection failed (${resp.status})`);
    }

    const reader = resp.body.getReader();
    const decoder = new TextDecoder();
    let buffer = '';

    let resolveEndpoint!: (endpoint: string) => void;
    let rejectEndpoint!: (err: Error) => void;
    const endpointPromise = new Promise<string>((res, rej) => {
      resolveEndpoint = res;
      rejectEndpoint = rej;
    });

    const timeout = setTimeout(() => {
      rejectEndpoint(new Error('SSE endpoint handshake timed out'));
    }, 8000);

    // Background SSE reader loop
    void (async () => {
      try {
        while (true) {
          const { done, value } = await reader.read();
          if (done) break;
          buffer += decoder.decode(value, { stream: true }).replace(/\r\n/g, '\n');

          let boundary: number;
          while ((boundary = buffer.indexOf('\n\n')) !== -1) {
            const block = buffer.slice(0, boundary);
            buffer = buffer.slice(boundary + 2);
            this.dispatchSseBlock(block, endpoint => {
              clearTimeout(timeout);
              resolveEndpoint(endpoint);
            });
          }
        }
      } catch (err) {
        if (!this.abortController?.signal.aborted) {
          this.onDisconnected?.(err instanceof Error ? err.message : 'SSE stream closed');
        }
      } finally {
        clearTimeout(timeout);
        const wasOpen = this.open;
        this.open = false;
        this.postUrl = null;
        this.rejectAllPending(new Error('SSE stream disconnected'));
        if (wasOpen && !this.abortController?.signal.aborted) {
          this.onDisconnected?.('SSE stream ended');
        }
      }
    })();

    const endpointPath = await endpointPromise;
    this.postUrl = new URL(endpointPath, this.sseUrl).toString();
    this.open = true;

    const initialized = await this.request(
      'initialize',
      {
        protocolVersion: '2024-11-05',
        capabilities: {},
        clientInfo: { name: 'anima-bridge-sse', version: bridgeVersion() },
      },
      8000,
    );
    this.serverInfo = readServerInfo(initialized);

    await this.postJson({ jsonrpc: '2.0', method: 'notifications/initialized' });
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
    this.postUrl = null;
    this.abortController?.abort();
    this.abortController = null;
    this.rejectAllPending(new Error('SSE client closed'));
  }

  private dispatchSseBlock(block: string, onEndpoint: (path: string) => void): void {
    let eventName = 'message';
    const dataLines: string[] = [];

    for (const line of block.split('\n')) {
      if (line.startsWith(':') || line.trim() === '') continue;
      if (line.startsWith('event:')) {
        eventName = line.slice('event:'.length).trim();
      } else if (line.startsWith('data:')) {
        dataLines.push(line.slice('data:'.length).trimStart());
      }
    }

    if (dataLines.length === 0) return;
    const data = dataLines.join('\n');

    if (eventName === 'endpoint') {
      onEndpoint(data.trim());
      return;
    }

    let msg: any;
    try {
      msg = JSON.parse(data);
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

  private async postJson(payload: unknown): Promise<void> {
    if (!this.postUrl) throw new Error('SSE endpoint not established');
    const headers: Record<string, string> = { 'Content-Type': 'application/json' };
    if (this.authToken) {
      headers.Authorization = `Bearer ${this.authToken}`;
    }
    const res = await fetch(this.postUrl, {
      method: 'POST',
      headers,
      body: JSON.stringify(payload),
    });
    if (!res.ok) {
      throw new Error(`SSE POST failed (${res.status})`);
    }
  }

  private request(method: string, params: Record<string, unknown>, timeoutMs: number): Promise<unknown> {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`SSE RPC '${method}' timed out after ${timeoutMs}ms`));
      }, timeoutMs);

      this.pending.set(id, { resolve, reject, timer });
      this.postJson({ jsonrpc: '2.0', id, method, params }).catch(err => {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(err instanceof Error ? err : new Error(String(err)));
      });
    });
  }

  private rejectAllPending(err: Error): void {
    for (const [id, entry] of this.pending.entries()) {
      clearTimeout(entry.timer);
      entry.reject(err);
      this.pending.delete(id);
    }
  }
}
