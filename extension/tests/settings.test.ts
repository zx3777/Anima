import assert from 'node:assert/strict';
import { test } from 'node:test';
import { migrateBridgeSettings, resolveEffectiveTheme } from '../src/shared/settings.ts';
import { DEFAULT_BRIDGE_SETTINGS } from '../src/shared/types.ts';

test('a fresh install lands on manual approval', () => {
  const settings = migrateBridgeSettings(undefined);
  assert.equal(settings.approvalMode, 'manual');
  assert.equal(settings.autoExecute, false);
  assert.equal(settings.countdownMs, 3000);
  assert.equal(settings.highRiskCountdownMs, 10000);
  assert.equal(settings.readOnlyInstant, true);
});

test('legacy settings without approvalMode keep their behaviour after upgrade', () => {
  const guarded = migrateBridgeSettings({ autoExecute: true, confirmHighRisk: true });
  assert.equal(guarded.approvalMode, 'instant');
  assert.equal(guarded.confirmHighRisk, true);

  const open = migrateBridgeSettings({ autoExecute: true, confirmHighRisk: false });
  assert.equal(open.approvalMode, 'instant');
  assert.equal(open.confirmHighRisk, false);

  const manual = migrateBridgeSettings({ autoExecute: false });
  assert.equal(manual.approvalMode, 'manual');
});

test('an explicit approvalMode always wins over the legacy mirror', () => {
  const settings = migrateBridgeSettings({ approvalMode: 'countdown', autoExecute: true });
  assert.equal(settings.approvalMode, 'countdown');
  // Mirror written for older builds: countdown degrades to manual, never to
  // unconfirmed execution.
  assert.equal(settings.autoExecute, false);
});

test('unrelated stored preferences survive the migration', () => {
  const settings = migrateBridgeSettings({
    serverUrl: 'ws://127.0.0.1:4000/ws',
    transport: 'sse',
    authToken: 'secret',
    bm25TopK: 7,
    showInlineChip: false,
  });
  assert.equal(settings.serverUrl, 'ws://127.0.0.1:4000/ws');
  assert.equal(settings.transport, 'sse');
  assert.equal(settings.authToken, 'secret');
  assert.equal(settings.bm25TopK, 7);
  assert.equal(settings.showInlineChip, false);
  assert.equal(settings.autoInsert, DEFAULT_BRIDGE_SETTINGS.autoInsert);
});

test('corrupt or out-of-range values fall back instead of breaking the countdown', () => {
  const settings = migrateBridgeSettings({
    approvalMode: 'nonsense',
    countdownMs: -5,
    highRiskCountdownMs: 10 ** 9,
    readOnlyInstant: 'yes',
  });
  assert.equal(settings.approvalMode, 'manual');
  assert.equal(settings.countdownMs, 1000);
  assert.equal(settings.highRiskCountdownMs, 60000);
  assert.equal(settings.readOnlyInstant, true);
});

test('migration is idempotent', () => {
  const once = migrateBridgeSettings({ approvalMode: 'countdown', countdownMs: 4500 });
  const twice = migrateBridgeSettings(once);
  assert.deepEqual(twice, once);
});

test('settings written before language and the brake existed gain safe defaults', () => {
  const settings = migrateBridgeSettings({ approvalMode: 'instant' });
  assert.equal(settings.language, 'auto');
  assert.equal(settings.maxAutoRounds, 25);
});

test('an invalid language falls back to auto', () => {
  assert.equal(migrateBridgeSettings({ language: 'klingon' }).language, 'auto');
  assert.equal(migrateBridgeSettings({ language: 42 }).language, 'auto');
  // Every shipped locale survives untouched.
  for (const locale of ['en', 'zh-TW', 'zh-CN', 'es']) {
    assert.equal(migrateBridgeSettings({ language: locale }).language, locale);
  }
});

test('the automation brake keeps 0 but rejects nonsense', () => {
  // 0 is meaningful: it disables the brake, so it must not be "corrected".
  assert.equal(migrateBridgeSettings({ maxAutoRounds: 0 }).maxAutoRounds, 0);
  assert.equal(migrateBridgeSettings({ maxAutoRounds: 5 }).maxAutoRounds, 5);
  assert.equal(migrateBridgeSettings({ maxAutoRounds: 7.9 }).maxAutoRounds, 7);
  assert.equal(migrateBridgeSettings({ maxAutoRounds: -3 }).maxAutoRounds, 25);
  assert.equal(migrateBridgeSettings({ maxAutoRounds: 'lots' }).maxAutoRounds, 25);
  assert.equal(migrateBridgeSettings({ maxAutoRounds: 10 ** 9 }).maxAutoRounds, 1000);
});

test('migration stays idempotent with the new fields', () => {
  const once = migrateBridgeSettings({ language: 'zh-CN', maxAutoRounds: 8 });
  assert.deepEqual(migrateBridgeSettings(once), once);
});

test('theme defaults to light, rejects invalid values, and resolves auto against system preference', () => {
  assert.equal(migrateBridgeSettings(undefined).theme, 'light');
  assert.equal(migrateBridgeSettings({ theme: 'neon' }).theme, 'light');
  assert.equal(migrateBridgeSettings({ theme: 'dark' }).theme, 'dark');
  assert.equal(migrateBridgeSettings({ theme: 'auto' }).theme, 'auto');

  assert.equal(resolveEffectiveTheme('light', true), 'light');
  assert.equal(resolveEffectiveTheme('dark', false), 'dark');
  assert.equal(resolveEffectiveTheme('auto', false), 'light');
  assert.equal(resolveEffectiveTheme('auto', true), 'dark');
});

test('normalizes customInstructions and periodic reminder rounds idempotently', () => {
  assert.equal(migrateBridgeSettings(undefined).customInstructions, '');
  assert.equal(migrateBridgeSettings(undefined).customInstructionsEveryNRounds, 0);
  assert.equal(migrateBridgeSettings({ customInstructions: 123 as unknown as string }).customInstructions, '');
  assert.equal(migrateBridgeSettings({ customInstructionsEveryNRounds: -5 }).customInstructionsEveryNRounds, 0);
  assert.equal(migrateBridgeSettings({ customInstructionsEveryNRounds: 5.8 }).customInstructionsEveryNRounds, 5);
  assert.equal(migrateBridgeSettings({ customInstructionsEveryNRounds: 999 }).customInstructionsEveryNRounds, 100);
  const once = migrateBridgeSettings({ customInstructions: 'Rule A', customInstructionsEveryNRounds: 4 });
  assert.deepEqual(migrateBridgeSettings(once), once);
});
