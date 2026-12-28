import { isComposerEffectivelyEmpty } from '../../shared/batchExecutor.ts';
import {
  attachFileToDom,
  dispatchPlainEnter,
  extractMaterialIconName,
  findFirstVisible,
  isButtonEnabled,
  isElementVisible,
  pollUntil,
  readEditor,
  readTextExcludingThoughts,
  writeEditor,
} from './domUtils.ts';
import type { SiteAdapter } from './types.ts';

const GEMINI_INPUT_SELECTORS = [
  'rich-textarea .ql-editor[contenteditable="true"]',
  'div.ql-editor.textarea[contenteditable="true"]',
  'div.ql-editor[contenteditable="true"]',
  'div[contenteditable="true"][role="textbox"]',
];

const GEMINI_COMPOSER_ROOT_SELECTOR =
  '.input-area-container, .chat-input-container, .input-area, .text-input-field, input-area-v2, form';

const GEMINI_MESSAGE_SELECTORS = [
  'model-response',
  '.model-response-text',
];

const SEND_ICON_NAMES = new Set(['send', 'arrow_upward', 'arrow_upward_alt', 'north', 'paper_plane']);
const STOP_ICON_NAMES = new Set(['stop', 'stop_circle', 'pause', 'pause_circle', 'square', 'crop_square']);
const NON_SEND_ICON_NAMES = new Set([
  ...STOP_ICON_NAMES,
  'mic',
  'mic_none',
  'mic_off',
  'keyboard_voice',
  'add',
  'add_circle',
  'attach_file',
  'attachment',
  'upload_file',
  'tune',
  'more_vert',
  'more_horiz',
]);

const SEND_LABEL_RE = /^(send|submit|发送|發送|傳送|传送|送出|提交|送信|enviar)/i;
const STOP_LABEL_RE = /(stop|cancel|停止|中止|detener)/i;

function normalizeGeminiPath(pathname: string): string {
  const stripped = pathname.replace(/^\/u\/\d+(?=\/)/, '').replace(/\/+$/, '');
  return stripped || '/';
}

function isGeminiLandingRoute(pathname: string): boolean {
  const norm = normalizeGeminiPath(pathname);
  return norm === '/' || norm === '/app';
}

/**
 * Gemini migrates the URL from `/app` (or `/u/N/app`) to `/app/<conversationId>` on the
 * very first message turn; keep active turn tracking intact across that migration.
 */
export function isSameGeminiConversation(prevUrl: string, nextUrl: string): boolean {
  if (prevUrl === nextUrl) return true;
  try {
    const a = new URL(prevUrl);
    const b = new URL(nextUrl);
    if (a.origin !== b.origin) return false;
    const pa = normalizeGeminiPath(a.pathname);
    const pb = normalizeGeminiPath(b.pathname);
    if (pa === pb) return true;
    if (isGeminiLandingRoute(pa) && pb.startsWith('/app/')) return true;
    return false;
  } catch {
    return false;
  }
}

export function classifyGeminiButtonIconOrLabel(
  iconName: string | null,
  ariaLabel: string,
  classListText: string,
): 'send' | 'stop' | 'other' {
  if (iconName) {
    if (STOP_ICON_NAMES.has(iconName)) return 'stop';
    if (NON_SEND_ICON_NAMES.has(iconName)) return 'other';
    if (SEND_ICON_NAMES.has(iconName)) return 'send';
  }
  const label = ariaLabel.trim();
  if (
    STOP_LABEL_RE.test(label) ||
    classListText.includes('stop-button') ||
    classListText.includes('stop-icon') ||
    /(^|\s)stop(\s|$)/.test(classListText)
  ) {
    return 'stop';
  }
  if (SEND_LABEL_RE.test(label) || classListText.includes('send-button')) return 'send';
  return 'other';
}

function findGeminiInput(): Element | null {
  for (const sel of GEMINI_INPUT_SELECTORS) {
    for (const el of document.querySelectorAll(sel)) {
      if (isElementVisible(el)) return el;
    }
  }
  return null;
}

function isGeminiStopButtonElement(btn: Element): boolean {
  return Boolean(btn.querySelector('.stop-icon, [fonticon="stop"], [data-mat-icon-name="stop"]'));
}

const GEMINI_STOP_CANDIDATE_SELECTOR =
  'button.stop-button, .stop-icon, [fonticon="stop"], [data-mat-icon-name="stop"]';

function findGeminiComposerButton(role: 'send' | 'stop'): HTMLButtonElement | null {
  let root = findGeminiInput()?.closest(GEMINI_COMPOSER_ROOT_SELECTOR);
  while (root) {
    for (const btn of root.querySelectorAll('button')) {
      const buttonRole = isGeminiStopButtonElement(btn)
        ? 'stop'
        : classifyGeminiButtonIconOrLabel(
            extractMaterialIconName(btn),
            btn.getAttribute('aria-label') ?? btn.getAttribute('mattooltip') ?? '',
            btn.className,
          );
      if (buttonRole !== role) continue;
      if (isElementVisible(btn) && btn.getClientRects().length > 0) return btn;
    }
    root = root.parentElement?.closest(GEMINI_COMPOSER_ROOT_SELECTOR);
  }
  return null;
}

function isGeminiGeneratingNow(): boolean {
  if (findGeminiComposerButton('stop')) return true;
  for (const el of document.querySelectorAll(GEMINI_STOP_CANDIDATE_SELECTOR)) {
    const btn = el.tagName === 'BUTTON' ? el : el.closest('button');
    if (btn && isElementVisible(btn) && btn.getClientRects().length > 0) {
      return true;
    }
  }
  return false;
}

const GEMINI_INLINE_ANCHOR_SELECTORS = [
  '.leading-actions-wrapper',
  '.input-area .actions',
  '.chat-input-actions',
  '.input-area-container .actions-wrapper',
];

const GEMINI_DROP_ZONES = [
  'div[xapfileselectordropzone]',
  '.text-input-field',
  '.input-area',
  '.ql-editor',
  '.chat-input-container',
];

function getLatestGeminiAssistantMessage(): { source: Element; text: string } | null {
  for (const selector of GEMINI_MESSAGE_SELECTORS) {
    const source = Array.from(document.querySelectorAll(selector)).pop();
    if (!source) continue;
    return { source, text: readTextExcludingThoughts(source) };
  }
  return null;
}

export const geminiAdapter: SiteAdapter = {
  id: 'gemini',
  label: 'Gemini',
  tier: 'primary',
  matches: hostname => /(^|\.)gemini\.google\.com$/i.test(hostname),
  subMode: () => 'Chat',
  isSameConversation: isSameGeminiConversation,
  getInputText: () => readEditor(findGeminiInput()),
  insertText: text => writeEditor(findGeminiInput(), text),
  attachFile: file =>
    attachFileToDom(file, {
      fileInputSelectors: ['input[type="file"]'],
      dropZoneSelectors: GEMINI_DROP_ZONES,
      editor: findGeminiInput(),
    }),
  getInlineAnchor: () => findFirstVisible(GEMINI_INLINE_ANCHOR_SELECTORS),
  clickSend: () => {
    const btn = findGeminiComposerButton('send');
    if (!isButtonEnabled(btn)) return false;
    btn!.click();
    return true;
  },
  clickSendAsync: (timeoutMs = 5000, canSend = () => true) => {
    const started = Date.now();
    let lastClick = 0;
    let enterFallbackTried = false;
    return pollUntil(() => {
      const generating = isGeminiGeneratingNow();
      if (lastClick && (generating || isComposerEffectivelyEmpty(readEditor(findGeminiInput())))) {
        return true;
      }

      // The button may be enabled before Gemini has accepted Quill's input.
      // Give the composer time to settle, and treat a click as an attempt only.
      const now = Date.now();
      const waiting = now - started < 300 || (lastClick > 0 && now - lastClick < 600);
      if (waiting || generating || !canSend()) return false;

      const btn = findGeminiComposerButton('send');
      if (isButtonEnabled(btn)) {
        lastClick = now;
        btn!.click();
        return false;
      }

      if (!enterFallbackTried && now - started >= 1800) {
        enterFallbackTried = true;
        if (dispatchPlainEnter(findGeminiInput())) {
          lastClick = now;
        }
      }
      return false;
    }, timeoutMs);
  },
  getLatestAssistantMessage: getLatestGeminiAssistantMessage,
  getLatestAssistantTexts: () => {
    const reply = getLatestGeminiAssistantMessage();
    return reply ? [reply.text] : [];
  },
  isGenerating: isGeminiGeneratingNow,
};
