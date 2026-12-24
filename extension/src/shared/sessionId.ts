const TAB_SESSION_STORAGE_KEY = 'anima.bridge.tabSessionId';

let inMemoryFallbackId: string | null = null;

function fnv1a32Hex(input: string): string {
  let hash = 0x811c9dc5;
  for (let i = 0; i < input.length; i += 1) {
    hash ^= input.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193);
  }
  return (hash >>> 0).toString(16).padStart(8, '0');
}

export function sanitizeClientSessionId(raw: string): string {
  const cleaned = raw.trim().replace(/[^a-zA-Z0-9_-]/g, '_').slice(0, 64).replace(/^_+|_+$/g, '');
  return cleaned || 'default';
}

/**
 * Extracts a stable, cross-reload chat session identifier from known AI chat URLs.
 * Returns `null` when the page is a blank/new-chat landing route (e.g. `/app` or
 * `/u/1/app` before a conversation ID is assigned) so callers can use a per-tab
 * fallback ID until the URL transitions to a concrete chat ID.
 */
export function extractChatSessionIdFromUrl(urlStr: string): string | null {
  let url: URL;
  try {
    url = new URL(urlStr);
  } catch {
    return null;
  }

  const host = url.hostname.toLowerCase();
  const pathname = url.pathname;

  if (host === 'gemini.google.com') {
    const appMatch = pathname.match(/^(?:\/u\/\d+)?\/app\/([a-zA-Z0-9_-]+)/);
    if (appMatch) return sanitizeClientSessionId(`gemini_${appMatch[1]}`);
    const gemMatch = pathname.match(/^(?:\/u\/\d+)?\/gem\/[a-zA-Z0-9_-]+\/([a-zA-Z0-9_-]+)/);
    return gemMatch ? sanitizeClientSessionId(`gemini_${gemMatch[1]}`) : null;
  }

  if (host === 'aistudio.google.com') {
    const match = pathname.match(/^(?:\/app)?(?:\/u\/\d+)?\/prompts\/([a-zA-Z0-9_-]+)/);
    if (!match || match[1].toLowerCase().startsWith('new_')) return null;
    return sanitizeClientSessionId(`aistudio_${match[1]}`);
  }

  if (host === 'chatgpt.com' || host === 'chat.openai.com') {
    const match = pathname.match(/^(?:\/g\/[^/]+)?\/c\/([a-zA-Z0-9_-]+)/);
    return match ? sanitizeClientSessionId(`chatgpt_${match[1]}`) : null;
  }

  if (host === 'claude.ai') {
    const match = pathname.match(/^\/chat\/([a-zA-Z0-9_-]+)/);
    return match ? sanitizeClientSessionId(`claude_${match[1]}`) : null;
  }

  if (host === 'chat.deepseek.com') {
    const match = pathname.match(/^\/a\/chat\/s\/([a-zA-Z0-9_-]+)/);
    return match ? sanitizeClientSessionId(`deepseek_${match[1]}`) : null;
  }

  if (host === 'grok.com') {
    const match = pathname.match(/^\/chat\/([a-zA-Z0-9_-]+)/);
    return match ? sanitizeClientSessionId(`grok_${match[1]}`) : null;
  }

  const cleanPath = pathname.replace(/\/+$/, '');
  if (cleanPath && cleanPath !== '/') {
    return `web_${fnv1a32Hex(`${host}${cleanPath}`)}`;
  }

  return null;
}

function getOrCreateTabFallbackId(): string {
  try {
    if (typeof window !== 'undefined' && window.sessionStorage) {
      const existing = window.sessionStorage.getItem(TAB_SESSION_STORAGE_KEY);
      if (existing && existing.trim()) {
        return sanitizeClientSessionId(existing);
      }
      const rand =
        typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function'
          ? crypto.randomUUID().replace(/-/g, '').slice(0, 10)
          : Math.random().toString(36).slice(2, 12);
      const created = `tab_${rand}`;
      window.sessionStorage.setItem(TAB_SESSION_STORAGE_KEY, created);
      return created;
    }
  } catch {
    // Ignore storage restrictions in sandboxed frames
  }
  if (!inMemoryFallbackId) {
    inMemoryFallbackId = `tab_${Math.random().toString(36).slice(2, 12)}`;
  }
  return inMemoryFallbackId;
}

export function resolveCurrentChatSessionId(urlStr?: string): string {
  const href = urlStr ?? (typeof window !== 'undefined' ? window.location.href : '');
  const extracted = href ? extractChatSessionIdFromUrl(href) : null;
  if (extracted) {
    return extracted;
  }
  return getOrCreateTabFallbackId();
}
