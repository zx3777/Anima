import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  extractChatSessionIdFromUrl,
  sanitizeClientSessionId,
} from '../src/shared/sessionId.ts';

test('extracts Gemini session ID across default and multi-account /u/N routes', () => {
  assert.equal(
    extractChatSessionIdFromUrl('https://gemini.google.com/u/1/app/18b9543a5530c48b'),
    'gemini_18b9543a5530c48b',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://gemini.google.com/u/0/app/18b9543a5530c48b'),
    'gemini_18b9543a5530c48b',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://gemini.google.com/app/18b9543a5530c48b?hl=zh-CN'),
    'gemini_18b9543a5530c48b',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://gemini.google.com/u/1/gem/coding-partner/99aa88bb'),
    'gemini_99aa88bb',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://gemini.google.com/u/1/gem/coding-partner'),
    null,
  );
});

test('returns null for blank Gemini landing pages so per-tab fallback applies', () => {
  assert.equal(extractChatSessionIdFromUrl('https://gemini.google.com/app'), null);
  assert.equal(extractChatSessionIdFromUrl('https://gemini.google.com/u/1/app'), null);
  assert.equal(extractChatSessionIdFromUrl('https://gemini.google.com/u/1/app/'), null);
});

test('extracts ChatGPT, Claude, DeepSeek, and Grok session IDs', () => {
  assert.equal(
    extractChatSessionIdFromUrl('https://chatgpt.com/c/67b12345-abcd-4ef0-9999-111122223333'),
    'chatgpt_67b12345-abcd-4ef0-9999-111122223333',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://chatgpt.com/g/g-p-proj1/c/proj-chat-7'),
    'chatgpt_proj-chat-7',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://chat.openai.com/c/abc_123'),
    'chatgpt_abc_123',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://claude.ai/chat/9f8e7d6c-1234-5678'),
    'claude_9f8e7d6c-1234-5678',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://chat.deepseek.com/a/chat/s/ds-998877'),
    'deepseek_ds-998877',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://grok.com/chat/grok-42'),
    'grok_grok-42',
  );
});

test('extracts AI Studio prompt IDs across /app/u/N routes and ignores new_chat', () => {
  assert.equal(
    extractChatSessionIdFromUrl(
      'https://aistudio.google.com/app/u/1/prompts/1XjzIO5ulhShlcg2-12ACdXe-nYiC5gAY',
    ),
    'aistudio_1XjzIO5ulhShlcg2-12ACdXe-nYiC5gAY',
  );
  assert.equal(
    extractChatSessionIdFromUrl(
      'https://aistudio.google.com/prompts/1XjzIO5ulhShlcg2-12ACdXe-nYiC5gAY',
    ),
    'aistudio_1XjzIO5ulhShlcg2-12ACdXe-nYiC5gAY',
  );
  assert.equal(
    extractChatSessionIdFromUrl('https://aistudio.google.com/app/u/1/prompts/new_chat'),
    null,
  );
  assert.equal(extractChatSessionIdFromUrl('https://aistudio.google.com/'), null);
});

test('handles generic sites and invalid URLs cleanly', () => {
  const generic = extractChatSessionIdFromUrl('https://chat.example.com/room/alpha-1');
  assert.ok(generic && /^web_[0-9a-f]{8}$/.test(generic));
  assert.equal(extractChatSessionIdFromUrl('https://chat.example.com/'), null);
  assert.equal(extractChatSessionIdFromUrl('not-a-valid-url'), null);
  assert.equal(sanitizeClientSessionId('  ../weird/id!  '), 'weird_id');
});
