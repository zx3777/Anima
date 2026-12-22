export const ANIMA_SHADOW_CSS = `
:host {
  all: initial;
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, sans-serif;

  /* Light (soft & airy default) */
  --anima-bg: rgba(255, 255, 255, 0.96);
  --anima-surface: #f8fafc;
  --anima-card-bg: #ffffff;
  --anima-subbox-bg: #f8fafc;
  --anima-border: rgba(15, 23, 42, 0.09);
  --anima-border-strong: rgba(15, 23, 42, 0.16);
  --anima-text: #1e293b;
  --anima-text-strong: #0f172a;
  --anima-text-secondary: #475569;
  --anima-text-muted: #64748b;
  --anima-input-bg: #ffffff;
  --anima-btn-bg: #f1f5f9;
  --anima-btn-hover: #e2e8f0;
  --anima-btn-primary: linear-gradient(135deg, #0ea5e9 0%, #6366f1 100%);
  --anima-pre-bg: #f1f5f9;
  --anima-pre-text: #334155;
  --anima-pre-border: rgba(15, 23, 42, 0.07);
  --anima-header-bg: linear-gradient(90deg, rgba(14, 165, 233, 0.08), rgba(139, 92, 246, 0.08));
  --anima-fab-bg: rgba(255, 255, 255, 0.95);
  --anima-fab-border: rgba(14, 165, 233, 0.35);
  --anima-fab-shadow: 0 8px 24px rgba(15, 23, 42, 0.12), 0 0 14px rgba(14, 165, 233, 0.12);
  --anima-drawer-shadow: 0 18px 44px rgba(15, 23, 42, 0.14), 0 2px 10px rgba(15, 23, 42, 0.06);
  --anima-site-pill-bg: rgba(15, 23, 42, 0.06);
  --anima-tab-active-bg: rgba(14, 165, 233, 0.12);
  --anima-tab-active-text: #0284c7;

  --anima-badge-forged-bg: rgba(139, 92, 246, 0.12);
  --anima-badge-forged-text: #6d28d9;
  --anima-badge-upstream-bg: rgba(6, 182, 212, 0.12);
  --anima-badge-upstream-text: #0e7490;
  --anima-badge-builtin-bg: rgba(15, 23, 42, 0.07);
  --anima-badge-builtin-text: #475569;
  --anima-badge-danger-bg: rgba(244, 63, 94, 0.12);
  --anima-badge-danger-text: #be123c;
  --anima-badge-warn-bg: rgba(245, 158, 11, 0.16);
  --anima-badge-warn-text: #b45309;

  --anima-toast-bg: #f5f3ff;
  --anima-toast-border: rgba(139, 92, 246, 0.32);
  --anima-toast-text: #4c1d95;

  --anima-countdown-bg: #fffbeb;
  --anima-countdown-border: rgba(245, 158, 11, 0.45);
  --anima-countdown-text: #92400e;
  --anima-countdown-clock: #d97706;
  --anima-countdown-risk-bg: #fff1f2;
  --anima-countdown-risk-border: rgba(244, 63, 94, 0.45);
  --anima-countdown-risk-text: #9f1239;
  --anima-countdown-risk-clock: #e11d48;

  --anima-grant-bg: linear-gradient(180deg, rgba(139, 92, 246, 0.08), rgba(255, 255, 255, 0.98));
  --anima-grant-border: rgba(139, 92, 246, 0.35);
  --anima-grant-title: #6d28d9;

  --anima-warn-bg: rgba(245, 158, 11, 0.09);
  --anima-warn-border: rgba(245, 158, 11, 0.38);
  --anima-warn-text: #92400e;

  --anima-error-bg: rgba(244, 63, 94, 0.08);
  --anima-error-border: rgba(244, 63, 94, 0.35);
  --anima-error-text: #be123c;

  --anima-auto-bg: rgba(139, 92, 246, 0.07);
  --anima-auto-border: rgba(139, 92, 246, 0.25);
  --anima-auto-title: #6d28d9;
  --anima-auto-active-bg: rgba(14, 165, 233, 0.08);
  --anima-auto-active-border: rgba(14, 165, 233, 0.36);
  --anima-auto-active-title: #0369a1;

  --anima-btn-danger-border: rgba(244, 63, 94, 0.35);
  --anima-btn-danger-text: #e11d48;

  color: var(--anima-text);
}

:host([data-theme="dark"]) {
  --anima-bg: #0b1120;
  --anima-surface: #0f172a;
  --anima-card-bg: #0f172a;
  --anima-subbox-bg: rgba(15, 23, 42, 0.65);
  --anima-border: rgba(148, 163, 184, 0.16);
  --anima-border-strong: rgba(148, 163, 184, 0.28);
  --anima-text: #e2e8f0;
  --anima-text-strong: #f8fafc;
  --anima-text-secondary: #cbd5e1;
  --anima-text-muted: #94a3b8;
  --anima-input-bg: #0f172a;
  --anima-btn-bg: #1e293b;
  --anima-btn-hover: #283548;
  --anima-btn-primary: linear-gradient(135deg, #0891b2 0%, #7c3aed 100%);
  --anima-pre-bg: #020617;
  --anima-pre-text: #cbd5e1;
  --anima-pre-border: rgba(148, 163, 184, 0.12);
  --anima-header-bg: linear-gradient(90deg, rgba(6, 182, 212, 0.12), rgba(139, 92, 246, 0.12));
  --anima-fab-bg: linear-gradient(135deg, #0b1120 0%, #131c31 100%);
  --anima-fab-border: rgba(6, 182, 212, 0.45);
  --anima-fab-shadow: 0 10px 28px rgba(0, 0, 0, 0.45), 0 0 18px rgba(6, 182, 212, 0.22);
  --anima-drawer-shadow: 0 22px 54px rgba(0, 0, 0, 0.65);
  --anima-site-pill-bg: rgba(148, 163, 184, 0.14);
  --anima-tab-active-bg: rgba(6, 182, 212, 0.16);
  --anima-tab-active-text: #22d3ee;

  --anima-badge-forged-bg: rgba(139, 92, 246, 0.22);
  --anima-badge-forged-text: #c4b5fd;
  --anima-badge-upstream-bg: rgba(6, 182, 212, 0.2);
  --anima-badge-upstream-text: #67e8f9;
  --anima-badge-builtin-bg: rgba(148, 163, 184, 0.16);
  --anima-badge-builtin-text: #cbd5e1;
  --anima-badge-danger-bg: rgba(244, 63, 94, 0.2);
  --anima-badge-danger-text: #fda4af;
  --anima-badge-warn-bg: rgba(251, 191, 36, 0.2);
  --anima-badge-warn-text: #fde68a;

  --anima-toast-bg: #211938;
  --anima-toast-border: rgba(167, 139, 250, 0.4);
  --anima-toast-text: #ede9fe;

  --anima-countdown-bg: #221a0b;
  --anima-countdown-border: rgba(251, 191, 36, 0.55);
  --anima-countdown-text: #fde68a;
  --anima-countdown-clock: #fbbf24;
  --anima-countdown-risk-bg: #2a1118;
  --anima-countdown-risk-border: rgba(244, 63, 94, 0.6);
  --anima-countdown-risk-text: #fecdd3;
  --anima-countdown-risk-clock: #fb7185;

  --anima-grant-bg: linear-gradient(180deg, rgba(124, 58, 237, 0.14), rgba(15, 23, 42, 0.95));
  --anima-grant-border: rgba(167, 139, 250, 0.65);
  --anima-grant-title: #ddd6fe;

  --anima-warn-bg: rgba(251, 191, 36, 0.1);
  --anima-warn-border: rgba(251, 191, 36, 0.45);
  --anima-warn-text: #fde68a;

  --anima-error-bg: rgba(244, 63, 94, 0.1);
  --anima-error-border: rgba(244, 63, 94, 0.45);
  --anima-error-text: #fda4af;

  --anima-auto-bg: rgba(124, 58, 237, 0.1);
  --anima-auto-border: rgba(167, 139, 250, 0.35);
  --anima-auto-title: #ddd6fe;
  --anima-auto-active-bg: rgba(6, 182, 212, 0.12);
  --anima-auto-active-border: rgba(34, 211, 238, 0.45);
  --anima-auto-active-title: #67e8f9;

  --anima-btn-danger-border: rgba(244, 63, 94, 0.4);
  --anima-btn-danger-text: #fda4af;

  color: var(--anima-text);
}

* {
  box-sizing: border-box;
}

.anima-fab {
  position: fixed;
  right: 18px;
  bottom: 22px;
  z-index: 2147483645;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 8px 14px;
  border-radius: 999px;
  border: 1px solid var(--anima-fab-border);
  background: var(--anima-fab-bg);
  backdrop-filter: blur(12px);
  color: var(--anima-text-strong);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  box-shadow: var(--anima-fab-shadow);
  transition: transform 0.15s ease, border-color 0.15s ease;
}

.anima-fab:hover {
  transform: translateY(-1px);
  border-color: #0ea5e9;
}

.anima-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #94a3b8;
  flex-shrink: 0;
}
.anima-dot.connected {
  background: #10b981;
  box-shadow: 0 0 7px rgba(16, 185, 129, 0.55);
}
.anima-dot.connecting {
  background: #a855f7;
}
.anima-dot.error {
  background: #f43f5e;
}

.anima-drawer {
  position: fixed;
  top: 12px;
  right: 12px;
  bottom: 12px;
  width: 390px;
  max-width: calc(100vw - 24px);
  z-index: 2147483646;
  display: flex;
  flex-direction: column;
  background: var(--anima-bg);
  backdrop-filter: blur(16px);
  border: 1px solid var(--anima-border-strong);
  border-radius: 14px;
  box-shadow: var(--anima-drawer-shadow);
  overflow: hidden;
  font-size: 13px;
  line-height: 1.45;
  color: var(--anima-text);
}

.anima-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 14px;
  background: var(--anima-header-bg);
  border-bottom: 1px solid var(--anima-border);
}

.anima-brand {
  display: flex;
  align-items: center;
  gap: 7px;
  font-weight: 700;
  font-size: 14px;
  letter-spacing: 0.01em;
  color: var(--anima-text-strong);
}

.anima-site-pill {
  font-size: 11px;
  font-weight: 500;
  padding: 2px 7px;
  border-radius: 999px;
  background: var(--anima-site-pill-bg);
  color: var(--anima-text-secondary);
}

.anima-version-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 12px;
  font-size: 11px;
  color: var(--anima-text-muted);
  background: var(--anima-surface);
  border-bottom: 1px solid var(--anima-border);
}

.anima-tabs {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 4px;
  padding: 8px 10px;
  background: var(--anima-surface);
  border-bottom: 1px solid var(--anima-border);
}

.anima-tab {
  border: none;
  background: transparent;
  color: var(--anima-text-muted);
  padding: 6px 4px;
  border-radius: 8px;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}

.anima-tab.active {
  background: var(--anima-tab-active-bg);
  color: var(--anima-tab-active-text);
}

.anima-body {
  flex: 1;
  overflow-y: auto;
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.anima-toolbar {
  display: flex;
  gap: 6px;
  align-items: center;
}

.anima-input {
  width: 100%;
  padding: 7px 10px;
  border-radius: 8px;
  border: 1px solid var(--anima-border-strong);
  background: var(--anima-input-bg);
  color: var(--anima-text-strong);
  font-size: 12px;
  outline: none;
}

.anima-input:focus {
  border-color: #0ea5e9;
}

.anima-btn {
  padding: 6px 10px;
  border-radius: 8px;
  border: 1px solid var(--anima-border-strong);
  background: var(--anima-btn-bg);
  color: var(--anima-text-strong);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}

.anima-btn:hover:not(:disabled) {
  background: var(--anima-btn-hover);
  border-color: #0ea5e9;
}

.anima-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.anima-btn.primary {
  background: var(--anima-btn-primary);
  border-color: transparent;
  color: #ffffff;
}

.anima-btn.primary:hover:not(:disabled) {
  filter: brightness(1.06);
  background: var(--anima-btn-primary);
}

.anima-btn.danger {
  border-color: var(--anima-btn-danger-border);
  color: var(--anima-btn-danger-text);
}

.anima-card {
  border: 1px solid var(--anima-border);
  background: var(--anima-card-bg);
  border-radius: 10px;
  padding: 9px 10px;
  box-shadow: 0 1px 2px rgba(15, 23, 42, 0.03);
}

.anima-card-grant {
  border-color: var(--anima-grant-border);
  background: var(--anima-grant-bg);
}

.anima-card-warn {
  border-color: var(--anima-warn-border);
  background: var(--anima-warn-bg);
}

.anima-card-error {
  border-color: var(--anima-error-border);
  background: var(--anima-error-bg);
  color: var(--anima-error-text);
}

.anima-card-auto {
  padding: 9px 10px;
  border-radius: 8px;
  background: var(--anima-auto-bg);
  border: 1px solid var(--anima-auto-border);
}

.anima-card-auto.active {
  background: var(--anima-auto-active-bg);
  border-color: var(--anima-auto-active-border);
}

.anima-subbox {
  padding: 8px;
  border-radius: 8px;
  background: var(--anima-subbox-bg);
  border: 1px solid var(--anima-border);
}

.anima-subbox.mismatch {
  border-color: var(--anima-warn-border);
}

.anima-hint-warn {
  padding: 8px;
  border-radius: 8px;
  background: var(--anima-warn-bg);
  border: 1px solid var(--anima-warn-border);
  font-size: 11px;
  color: var(--anima-warn-text);
}

.anima-strong {
  color: var(--anima-text-strong);
}

.anima-secondary {
  color: var(--anima-text-secondary);
}

.anima-muted {
  color: var(--anima-text-muted);
}

.anima-warn-text {
  color: var(--anima-warn-text);
}

.anima-grant-title {
  color: var(--anima-grant-title);
}

.anima-auto-title {
  color: var(--anima-auto-title);
}

.anima-card-auto.active .anima-auto-title {
  color: var(--anima-auto-active-title);
}

.anima-row-divider {
  padding: 6px 0;
  border-top: 1px solid var(--anima-border);
}

.anima-group-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 11px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--anima-text-muted);
  margin-bottom: 6px;
}

.anima-tool-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 6px 0;
  border-top: 1px solid var(--anima-border);
}

.anima-tool-row:first-of-type {
  border-top: none;
}

.anima-badge {
  display: inline-block;
  padding: 1px 6px;
  border-radius: 999px;
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
}

.anima-badge.forged {
  background: var(--anima-badge-forged-bg);
  color: var(--anima-badge-forged-text);
}

.anima-badge.upstream {
  background: var(--anima-badge-upstream-bg);
  color: var(--anima-badge-upstream-text);
}

.anima-badge.builtin {
  background: var(--anima-badge-builtin-bg);
  color: var(--anima-badge-builtin-text);
}

.anima-badge.danger {
  background: var(--anima-badge-danger-bg);
  color: var(--anima-badge-danger-text);
}

.anima-badge.warn {
  background: var(--anima-badge-warn-bg);
  color: var(--anima-badge-warn-text);
}

.anima-pre {
  margin: 6px 0 0;
  padding: 8px;
  border-radius: 6px;
  background: var(--anima-pre-bg);
  border: 1px solid var(--anima-pre-border);
  color: var(--anima-pre-text);
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 11px;
  max-height: 150px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-word;
}

.anima-toast {
  padding: 7px 10px;
  border-radius: 8px;
  background: var(--anima-toast-bg);
  border: 1px solid var(--anima-toast-border);
  color: var(--anima-toast-text);
  font-size: 12px;
}

.anima-toast-floating {
  position: fixed;
  right: 18px;
  bottom: 68px;
  z-index: 2147483645;
  max-width: min(320px, calc(100vw - 36px));
  box-shadow: var(--anima-fab-shadow);
}

.anima-countdown {
  position: fixed;
  right: 18px;
  bottom: 68px;
  z-index: 2147483646;
  width: min(340px, calc(100vw - 36px));
  padding: 10px 12px;
  border-radius: 10px;
  background: var(--anima-countdown-bg);
  border: 1px solid var(--anima-countdown-border);
  box-shadow: var(--anima-fab-shadow);
  font-size: 12px;
  color: var(--anima-countdown-text);
}

/* Inside the open drawer the banner flows with the body so the fixed drawer
   panel can never occlude it. */
.anima-countdown.inline {
  position: static;
  width: auto;
  margin-bottom: 10px;
  box-shadow: none;
}

.anima-countdown.high-risk {
  background: var(--anima-countdown-risk-bg);
  border-color: var(--anima-countdown-risk-border);
  color: var(--anima-countdown-risk-text);
}

.anima-countdown-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.anima-countdown-clock {
  font-variant-numeric: tabular-nums;
  font-weight: 700;
  font-size: 15px;
  color: var(--anima-countdown-clock);
  min-width: 44px;
}

.anima-countdown.high-risk .anima-countdown-clock {
  color: var(--anima-countdown-risk-clock);
}

.anima-countdown-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--anima-text-strong);
  font-weight: 600;
}

.anima-countdown-track {
  margin-top: 8px;
  height: 3px;
  border-radius: 999px;
  background: rgba(148, 163, 184, 0.3);
  overflow: hidden;
}

.anima-countdown-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--anima-countdown-clock);
  transition: width 200ms linear;
}

.anima-countdown.high-risk .anima-countdown-fill {
  background: var(--anima-countdown-risk-clock);
}

.anima-countdown-detail {
  margin-top: 6px;
  font-size: 11px;
  opacity: 0.85;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.anima-countdown-paused {
  margin-top: 6px;
  font-size: 11px;
  color: var(--anima-text-secondary);
}

.anima-footer {
  padding: 10px 12px;
  background: var(--anima-surface);
  border-top: 1px solid var(--anima-border);
  display: flex;
  gap: 8px;
}

.anima-toggle {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 5px 0;
  font-size: 12px;
}

.anima-diff-box {
  margin-top: 8px;
  border: 1px solid var(--anima-border);
  border-radius: 8px;
  overflow: hidden;
  flex-shrink: 0;
  min-width: 0;
  background: var(--anima-pre-bg, var(--anima-subbox-bg));
}

.anima-diff-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 6px;
  padding: 5px 8px;
  border-bottom: 1px solid var(--anima-border);
  font-size: 11px;
  color: var(--anima-text-muted);
}

.anima-diff-pre {
  margin: 0;
  padding: 6px 0;
  max-height: 260px;
  overflow: auto;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11px;
  line-height: 1.45;
}

.anima-diff-pre.wrap {
  overflow-x: hidden;
}

.anima-diff-line {
  display: flex;
  align-items: stretch;
  padding: 0;
}

.anima-diff-line.msg {
  display: block;
  padding: 0 8px;
  white-space: pre-wrap;
}

.anima-diff-pre.nowrap .anima-diff-line {
  min-width: max-content;
}

.anima-diff-gutter {
  display: inline-flex;
  flex-shrink: 0;
  user-select: none;
  border-right: 1px solid var(--anima-border);
  margin-right: 6px;
}

.anima-diff-ln {
  width: 30px;
  padding: 0 4px;
  text-align: right;
  color: var(--anima-text-muted);
  opacity: 0.72;
  font-variant-numeric: tabular-nums;
  flex-shrink: 0;
}

.anima-diff-code {
  flex: 1;
  min-width: 0;
  padding-right: 8px;
  white-space: pre;
}

.anima-diff-pre.wrap .anima-diff-code {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  word-break: break-word;
}

.anima-turn-group {
  flex-shrink: 0;
  min-width: 0;
  border: 1px solid var(--anima-border);
  border-radius: 10px;
  background: var(--anima-card-bg);
  overflow: hidden;
}

.anima-turn-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 8px 10px;
  cursor: pointer;
  user-select: none;
  flex-shrink: 0;
}

.anima-turn-head:hover {
  background: var(--anima-subbox-bg);
}

.anima-turn-note {
  font-size: 11px;
  color: var(--anima-text-muted);
  margin-top: 3px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  cursor: pointer;
}

.anima-turn-note:hover {
  color: var(--anima-text);
}

.anima-turn-note.expanded {
  white-space: pre-wrap;
  overflow: visible;
  text-overflow: clip;
  word-break: break-word;
  line-height: 1.4;
}

.anima-turn-body {
  border-top: 1px solid var(--anima-border);
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  background: var(--anima-subbox-bg);
  flex-shrink: 0;
  min-width: 0;
}

.anima-turn-body .anima-card {
  margin-bottom: 0;
  flex-shrink: 0;
  min-width: 0;
}

.anima-diff-line.add {
  background: rgba(16, 185, 129, 0.16);
  color: #047857;
}

.anima-diff-line.del {
  background: rgba(239, 68, 68, 0.14);
  color: #b91c1c;
}

.anima-diff-line.hunk {
  background: rgba(14, 165, 233, 0.12);
  color: #0369a1;
  font-weight: 600;
}

.anima-diff-line.meta {
  color: var(--anima-text-muted);
}

:host([data-theme='dark']) .anima-diff-line.add {
  background: rgba(16, 185, 129, 0.22);
  color: #6ee7b7;
}

:host([data-theme='dark']) .anima-diff-line.del {
  background: rgba(239, 68, 68, 0.22);
  color: #fca5a5;
}

:host([data-theme='dark']) .anima-diff-line.hunk {
  background: rgba(56, 189, 248, 0.18);
  color: #7dd3fc;
}

.anima-stat-add {
  color: #059669;
  font-weight: 600;
}

.anima-stat-del {
  color: #dc2626;
  font-weight: 600;
}

:host([data-theme='dark']) .anima-stat-add {
  color: #34d399;
}

:host([data-theme='dark']) .anima-stat-del {
  color: #f87171;
}

.anima-snap-path {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11px;
  word-break: break-all;
  color: var(--anima-text-strong);
  margin-top: 4px;
}

.anima-snap-confirm {
  margin-top: 6px;
  padding: 6px 8px;
  border-radius: 6px;
  background: var(--anima-warn-bg);
  border: 1px solid var(--anima-warn-border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  font-size: 11px;
}
`;
