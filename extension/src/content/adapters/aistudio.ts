import {
  attachFileToDom,
  dispatchCtrlOrMetaEnter,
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

const APPS_COMPOSER_SELECTOR = 'ms-code-assistant-chat, ms-applet-generator-form';

const AISTUDIO_CHAT_INPUT_SELECTORS = [
  'textarea.textarea[aria-label="Enter a prompt"]',
  'textarea.textarea[placeholder^="Start typing a prompt"]',
  '.prompt-box-container textarea',
  'ms-autosize-textarea textarea',
  'ms-prompt-box textarea',
  'textarea[aria-label*="prompt" i]',
  'textarea',
];

const AISTUDIO_APPS_INPUT_SELECTORS = [
  'ms-code-assistant-chat .input-container textarea',
  'ms-code-assistant-chat textarea',
  'ms-code-assistant-chat [role="textbox"][contenteditable]',
  'ms-applet-generator-form ms-autocomplete-textarea [role="textbox"][contenteditable]',
  'ms-applet-generator-form [role="textbox"][contenteditable]',
  'ms-applet-generator-form textarea',
];

const AISTUDIO_MESSAGE_SELECTORS = [
  'ms-chat-turn[data-turn-role="Model"]',
  '[data-turn-role="model"]',
  '.model-prompt-container',
  'ms-text-chunk',
];

const NEW_AISTUDIO_ROUTES = new Set([
  '/',
  '/app',
  '/app/apps',
  '/apps',
  '/app/prompts/new',
  '/app/prompts/new_chat',
  '/app/prompts/new-chat',
  '/prompts/new',
  '/prompts/new_chat',
  '/prompts/new-chat',
]);

const SEND_ICONS = new Set(['send', 'arrow_upward', 'arrow_upward_alt', 'play_arrow', 'north']);
const STOP_ICONS = new Set(['stop', 'stop_circle', 'pause', 'pause_circle', 'square', 'crop_square']);
const SEND_LABEL_RE = /^(run|send|build|submit|运行|運行|执行|執行|发送|發送|傳送|传送|送出|提交|构建|建置|ejecutar|enviar)/i;
const STOP_LABEL_RE = /(stop|cancel|停止|中止|detener)/i;

function normalizeAiStudioPath(pathname: string): string {
  const stripped = pathname.replace(/^\/u\/\d+(?=\/)/, '').replace(/\/+$/, '');
  return stripped || '/';
}

export function isAiStudioAppsRoute(pathname = window.location.pathname): boolean {
  const norm = normalizeAiStudioPath(pathname);
  return norm === '/app/apps' || norm.startsWith('/app/apps/') || norm === '/apps' || norm.startsWith('/apps/');
}

/**
 * Preserves turn tracking across first-send URL creation on AI Studio
 * (`/app/prompts/new_chat` -> `/app/prompts/<id>`, `/app/apps` -> `/app/apps/<id>`).
 */
export function isSameAiStudioConversation(prevUrl: string, nextUrl: string): boolean {
  if (prevUrl === nextUrl) return true;
  try {
    const a = new URL(prevUrl);
    const b = new URL(nextUrl);
    if (a.origin !== b.origin) return false;
    const pa = normalizeAiStudioPath(a.pathname);
    const pb = normalizeAiStudioPath(b.pathname);
    if (pa === pb) return true;
    if (NEW_AISTUDIO_ROUTES.has(pa)) {
      if ((pa.includes('apps') && pb.includes('apps/')) || (!pa.includes('apps') && /\/prompts\/[^/]+$/.test(pb))) {
        return !NEW_AISTUDIO_ROUTES.has(pb);
      }
    }
    return false;
  } catch {
    return false;
  }
}

function findAiStudioInput(): Element | null {
  const selectors = isAiStudioAppsRoute() ? AISTUDIO_APPS_INPUT_SELECTORS : AISTUDIO_CHAT_INPUT_SELECTORS;
  for (const sel of selectors) {
    for (const el of document.querySelectorAll(sel)) {
      if (el.closest('.monaco-editor')) continue;
      if (isElementVisible(el)) return el;
    }
  }
  return null;
}

function isStopButton(btn: HTMLButtonElement): boolean {
  const icon = extractMaterialIconName(btn);
  if (icon && STOP_ICONS.has(icon)) return true;
  const aria = btn.getAttribute('aria-label') ?? '';
  const txt = btn.textContent ?? '';
  return (
    STOP_LABEL_RE.test(aria) ||
    STOP_LABEL_RE.test(txt) ||
    btn.classList.contains('stop-button') ||
    btn.classList.contains('stoppable') ||
    btn.classList.contains('stop-generating')
  );
}

function isSendButton(btn: HTMLButtonElement): boolean {
  if (isStopButton(btn)) return false;
  const icon = extractMaterialIconName(btn);
  if (icon && SEND_ICONS.has(icon)) return true;
  const aria = (btn.getAttribute('aria-label') ?? '').trim();
  const txt = (btn.textContent ?? '').trim();
  if (SEND_LABEL_RE.test(aria) || SEND_LABEL_RE.test(txt)) return true;
  if (btn.classList.contains('send-button')) return true;
  return Boolean(btn.closest('ms-run-button, run-button'));
}

const AISTUDIO_CHAT_COMPOSER_SELECTOR =
  '.prompt-box-container, ms-prompt-box, .prompt-input-wrapper, ms-run-button, run-button';

const AISTUDIO_STOP_CANDIDATE_SELECTOR = [
  'button.stop-button',
  'button.stoppable',
  'button.stop-generating',
  'ms-run-button button',
  'run-button button',
  'button[aria-label*="stop" i]',
  'button[aria-label*="cancel" i]',
  'button[aria-label*="停止"]',
  'button[aria-label*="中止"]',
  'button[aria-label*="detener" i]',
].join(', ');

function findAiStudioSendButton(): HTMLButtonElement | null {
  const scope: ParentNode = isAiStudioAppsRoute()
    ? (document.querySelector(APPS_COMPOSER_SELECTOR) ?? document)
    : (document.querySelector('.prompt-box-container, ms-prompt-box, .prompt-input-wrapper') ?? document);

  const preferred = [
    'ms-run-button button',
    'run-button button',
    'button[aria-label="Run" i]',
    'button[aria-label="Build" i]',
    'button.send-button',
    'button[type="submit"]',
  ];
  for (const sel of preferred) {
    for (const btn of scope.querySelectorAll<HTMLButtonElement>(sel)) {
      if (isSendButton(btn) && isElementVisible(btn)) return btn;
    }
  }
  for (const btn of scope.querySelectorAll<HTMLButtonElement>('button')) {
    if (isSendButton(btn) && isElementVisible(btn)) return btn;
  }
  return null;
}

function isAiStudioGenerating(): boolean {
  const composerScope = isAiStudioAppsRoute()
    ? document.querySelector(APPS_COMPOSER_SELECTOR)
    : document.querySelector(AISTUDIO_CHAT_COMPOSER_SELECTOR);

  if (composerScope) {
    for (const btn of composerScope.querySelectorAll<HTMLButtonElement>('button')) {
      if (isStopButton(btn) && isElementVisible(btn)) return true;
    }
  }

  for (const btn of document.querySelectorAll<HTMLButtonElement>(AISTUDIO_STOP_CANDIDATE_SELECTOR)) {
    if (isStopButton(btn) && isElementVisible(btn)) return true;
  }
  return false;
}

const AISTUDIO_INLINE_CHAT_ANCHORS = [
  '.buttons-row .button-wrapper',
  '.buttons-row',
  '.prompt-box-container .buttons-row',
  '.prompt-input-wrapper .actions-container',
];

const AISTUDIO_INLINE_APPS_ANCHORS = [
  'ms-code-assistant-chat .input-container .actions',
  'ms-code-assistant-chat .input-container',
  'ms-applet-generator-form .actions',
];

function getLatestAiStudioAssistantMessage(): { source: Element; text: string } | null {
  for (const sel of AISTUDIO_MESSAGE_SELECTORS) {
    const source = Array.from(document.querySelectorAll(sel)).pop();
    if (!source) continue;
    return { source, text: readTextExcludingThoughts(source) };
  }
  return null;
}

const AISTUDIO_DROP_ZONES = [
  '.prompt-box-container',
  'ms-prompt-box',
  'ms-code-assistant-chat .input-container',
  'ms-applet-generator-form',
];

export const aiStudioAdapter: SiteAdapter = {
  id: 'aistudio',
  label: 'AI Studio',
  tier: 'primary',
  matches: hostname => /(^|\.)aistudio\.google\.com$/i.test(hostname),
  subMode: () => (isAiStudioAppsRoute() ? 'Apps' : 'Chat'),
  isSameConversation: isSameAiStudioConversation,
  getInputText: () => readEditor(findAiStudioInput()),
  insertText: text => writeEditor(findAiStudioInput(), text),
  attachFile: file =>
    attachFileToDom(file, {
      fileInputSelectors: ['input[type="file"]'],
      dropZoneSelectors: AISTUDIO_DROP_ZONES,
      editor: findAiStudioInput(),
    }),
  getInlineAnchor: () =>
    findFirstVisible(
      isAiStudioAppsRoute() ? AISTUDIO_INLINE_APPS_ANCHORS : AISTUDIO_INLINE_CHAT_ANCHORS,
      '.monaco-editor',
    ),
  clickSend: () => {
    const btn = findAiStudioSendButton();
    if (isButtonEnabled(btn)) {
      btn!.click();
      return true;
    }
    return false;
  },
  clickSendAsync: async (timeoutMs, canSend = () => true) => {
    const clicked = await pollUntil(() => {
      if (!canSend() || isAiStudioGenerating()) return false;
      const btn = findAiStudioSendButton();
      if (!isButtonEnabled(btn)) return false;
      btn!.click();
      return true;
    }, timeoutMs);
    if (clicked) return true;
    if (canSend() && !isAiStudioGenerating() && !isAiStudioAppsRoute()) {
      return dispatchCtrlOrMetaEnter(findAiStudioInput());
    }
    return false;
  },
  getLatestAssistantMessage: getLatestAiStudioAssistantMessage,
  getLatestAssistantTexts: () => {
    const results: string[] = [];
    for (const sel of AISTUDIO_MESSAGE_SELECTORS) {
      const nodes = document.querySelectorAll(sel);
      if (nodes.length > 0) {
        nodes.forEach(node => {
          const txt = readTextExcludingThoughts(node);
          if (txt.includes('<anima_call')) {
            results.push(txt);
          }
        });
        if (results.length > 0) break;
      }
    }
    return results;
  },
  isGenerating: isAiStudioGenerating,
};
