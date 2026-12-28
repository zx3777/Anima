export function readEditor(el: Element | null): string {
  if (!el) return '';
  if (el instanceof HTMLTextAreaElement || el instanceof HTMLInputElement) {
    return el.value;
  }
  return (el as HTMLElement).innerText ?? el.textContent ?? '';
}

function placeCaretAtEnd(el: HTMLElement): void {
  const sel = window.getSelection();
  if (!sel) return;
  const range = document.createRange();
  range.selectNodeContents(el);
  range.collapse(false);
  sel.removeAllRanges();
  sel.addRange(range);
}

function normalizeEditorCheckText(text: string): string {
  return text.replace(/[\u200B\u200C\u200D\uFEFF]/g, '').replace(/\u00A0/g, ' ');
}

/**
 * Writes text into `<textarea>` / `<input>` or Quill / ProseMirror rich-text editors
 * while preserving newlines and triggering framework input listeners.
 */
export function writeEditor(el: Element | null, text: string): boolean {
  if (!el) return false;
  if (el instanceof HTMLTextAreaElement || el instanceof HTMLInputElement) {
    const prev = el.value;
    const next = prev.trim() ? `${prev.trimEnd()}\n\n${text}` : text;
    el.focus();
    const proto =
      el instanceof HTMLTextAreaElement
        ? HTMLTextAreaElement.prototype
        : HTMLInputElement.prototype;
    const setter = Object.getOwnPropertyDescriptor(proto, 'value')?.set;
    setter?.call(el, next);
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  }

  const htmlEl = el as HTMLElement;
  htmlEl.focus();
  placeCaretAtEnd(htmlEl);
  const hasExisting = normalizeEditorCheckText(htmlEl.innerText).trim().length > 0;
  const payload = hasExisting ? `\n\n${text}` : text;

  let inserted = false;
  try {
    inserted = document.execCommand('insertText', false, payload);
  } catch {
    inserted = false;
  }

  const expectedProbe = normalizeEditorCheckText(text.slice(0, Math.min(text.length, 24)));
  const currentEditorText = normalizeEditorCheckText(htmlEl.innerText);
  if (!inserted || !currentEditorText.includes(expectedProbe)) {
    if (!hasExisting) {
      htmlEl.textContent = '';
    }
    const lines = payload.split('\n');
    for (const line of lines) {
      const p = document.createElement('p');
      if (line.length === 0) {
        p.appendChild(document.createElement('br'));
      } else {
        p.textContent = line;
      }
      htmlEl.appendChild(p);
    }
    htmlEl.dispatchEvent(
      new InputEvent('input', { bubbles: true, inputType: 'insertText', data: payload }),
    );
  }
  return true;
}

export function isElementVisible(el: Element | null): boolean {
  if (!el || !(el as HTMLElement).isConnected) return false;
  if ((el as HTMLElement).hidden || el.closest('[hidden]')) return false;
  const style = window.getComputedStyle(el);
  return style.display !== 'none' && style.visibility !== 'hidden' && style.visibility !== 'collapse';
}

export function isButtonEnabled(btn: HTMLButtonElement | null): boolean {
  if (!btn || !isElementVisible(btn)) return false;
  if (btn.disabled || btn.getAttribute('aria-disabled') === 'true') return false;
  if (btn.classList.contains('disabled') || btn.classList.contains('mat-mdc-button-disabled')) {
    return false;
  }
  return true;
}

const ICON_ELEMENT_SELECTOR = [
  'mat-icon',
  '.mat-icon',
  '.material-icons',
  '.material-symbols-outlined',
  '.material-symbols-rounded',
  '.google-symbols',
  '[fonticon]',
  '[data-mat-icon-name]',
  '[svgicon]',
].join(', ');

const ICON_TOKEN_RE = /^[a-z0-9_ -]{1,40}$/i;

export function extractMaterialIconName(btn: Element): string | null {
  const ownFontIcon =
    btn.getAttribute('fonticon') ??
    btn.getAttribute('data-mat-icon-name') ??
    btn.getAttribute('svgicon');
  if (ownFontIcon && ICON_TOKEN_RE.test(ownFontIcon.trim())) {
    return ownFontIcon.trim().toLowerCase().replace(/[\s-]+/g, '_');
  }

  const iconEl = btn.querySelector(ICON_ELEMENT_SELECTOR);
  if (!iconEl) return null;
  const attrIcon =
    iconEl.getAttribute('fonticon') ??
    iconEl.getAttribute('data-mat-icon-name') ??
    iconEl.getAttribute('svgicon');
  const raw = attrIcon ?? iconEl.textContent ?? '';
  const trimmed = raw.trim().toLowerCase().replace(/[\s-]+/g, '_');
  return trimmed && ICON_TOKEN_RE.test(trimmed) ? trimmed : null;
}

const THOUGHT_BLOCK_SELECTOR = [
  'model-thought',
  'ms-thought-chunk',
  '.thought-container',
  '.thinking-block',
  'mat-expansion-panel.thought-panel',
  '[data-test-id*="thought" i]',
  '[data-testid*="thought" i]',
].join(', ');

function readLiveTextExcluding(node: Node): string {
  if (node.nodeType === Node.TEXT_NODE) {
    return node.textContent ?? '';
  }
  if (node.nodeType !== Node.ELEMENT_NODE) {
    return '';
  }
  const el = node as HTMLElement;
  if (el.matches(THOUGHT_BLOCK_SELECTOR)) {
    return '';
  }
  if (!el.querySelector(THOUGHT_BLOCK_SELECTOR)) {
    return el.innerText || el.textContent || '';
  }
  const chunks: string[] = [];
  for (const child of Array.from(el.childNodes)) {
    const part = readLiveTextExcluding(child);
    if (part.trim().length > 0) {
      chunks.push(part);
    }
  }
  return chunks.join('\n');
}

const thoughtTextCache = new WeakMap<Element, { rawText: string; result: string }>();

/**
 * Extracts visible assistant message text while stripping collapsible thought/reasoning
 * panels on the live DOM so layout-aware `innerText` newlines stay intact.
 * Uses a `WeakMap` keyed by `node.textContent` (no reflow) so unchanged messages in
 * long conversations never trigger repeated synchronous `innerText` layout reflows.
 */
export function readTextExcludingThoughts(node: Element): string {
  const rawText = node.textContent;
  if (typeof rawText === 'string') {
    const cached = thoughtTextCache.get(node);
    if (cached && cached.rawText === rawText) {
      return cached.result;
    }
  }

  const hasThoughtChild =
    typeof (node as HTMLElement).querySelector === 'function' &&
    Boolean(node.querySelector(THOUGHT_BLOCK_SELECTOR));

  const result = hasThoughtChild
    ? readLiveTextExcluding(node)
    : (node as HTMLElement).innerText || node.textContent || '';

  if (typeof rawText === 'string') {
    thoughtTextCache.set(node, { rawText, result });
  }
  return result;
}

export async function pollUntil(
  attempt: () => boolean,
  timeoutMs = 2500,
  intervalMs = 100,
): Promise<boolean> {
  if (attempt()) return true;
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    await new Promise(resolve => setTimeout(resolve, intervalMs));
    if (attempt()) return true;
  }
  return false;
}

export function dispatchCtrlOrMetaEnter(el: Element | null): boolean {
  if (!el) return false;
  (el as HTMLElement).focus?.();
  const isMac = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform);
  const init: KeyboardEventInit = {
    key: 'Enter',
    code: 'Enter',
    keyCode: 13,
    which: 13,
    bubbles: true,
    cancelable: true,
    ctrlKey: !isMac,
    metaKey: isMac,
  };
  el.dispatchEvent(new KeyboardEvent('keydown', init));
  el.dispatchEvent(new KeyboardEvent('keyup', init));
  return true;
}

export function dispatchPlainEnter(el: Element | null): boolean {
  if (!el) return false;
  (el as HTMLElement).focus?.();
  const init: KeyboardEventInit = {
    key: 'Enter',
    code: 'Enter',
    keyCode: 13,
    which: 13,
    bubbles: true,
    cancelable: true,
  };
  el.dispatchEvent(new KeyboardEvent('keydown', init));
  el.dispatchEvent(new KeyboardEvent('keyup', init));
  return true;
}

export function findFirstVisible(selectors: string[], excludeClosest?: string): Element | null {
  for (const sel of selectors) {
    for (const el of document.querySelectorAll(sel)) {
      if (excludeClosest && el.closest(excludeClosest)) continue;
      if (isElementVisible(el)) return el;
    }
  }
  return null;
}

/**
 * Attaches a generated File into web AI composers cleanly via:
 * 1) native `<input type="file">` DataTransfer assignment,
 * 2) DragEvent (`dragenter`/`dragover`/`drop`) onto the drop zone, or
 * 3) ClipboardEvent (`paste`) onto the active editor.
 */
export async function attachFileToDom(
  file: File,
  opts: {
    fileInputSelectors?: string[];
    dropZoneSelectors?: string[];
    editor?: Element | null;
  },
): Promise<boolean> {
  const buildDt = (): DataTransfer | null => {
    try {
      const dt = new DataTransfer();
      dt.items.add(file);
      return dt;
    } catch {
      return null;
    }
  };

  const dtForInput = buildDt();
  if (dtForInput) {
    for (const sel of opts.fileInputSelectors ?? ['input[type="file"]']) {
      const input = document.querySelector<HTMLInputElement>(sel);
      if (!input) continue;
      try {
        input.files = dtForInput.files;
        input.dispatchEvent(new Event('input', { bubbles: true }));
        input.dispatchEvent(new Event('change', { bubbles: true }));
        return true;
      } catch {
        // Try next candidate
      }
    }
  }

  for (const sel of opts.dropZoneSelectors ?? []) {
    const zone = document.querySelector(sel);
    const dt = buildDt();
    if (!zone || !dt) continue;
    try {
      for (const evtName of ['dragenter', 'dragover', 'drop'] as const) {
        zone.dispatchEvent(
          new DragEvent(evtName, {
            bubbles: true,
            cancelable: true,
            dataTransfer: dt,
          }),
        );
      }
      return true;
    } catch {
      // Try next zone
    }
  }

  const dtForPaste = buildDt();
  if (opts.editor && dtForPaste && typeof ClipboardEvent !== 'undefined') {
    try {
      (opts.editor as HTMLElement).focus?.();
      opts.editor.dispatchEvent(
        new ClipboardEvent('paste', {
          bubbles: true,
          cancelable: true,
          clipboardData: dtForPaste,
        }),
      );
      return true;
    } catch {
      return false;
    }
  }

  return false;
}
