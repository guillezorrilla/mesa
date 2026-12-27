import { expect, test } from 'vitest';
import { chatItems } from '../chatItems';
import { footerText, matches, messageText } from './messageText';

test('reply actions retain code fences and search only selected pins when requested', () => {
  const items = chatItems(
    [
      {
        id: 'r',
        at: null,
        from: 'agent',
        segments: [
          { code: false, text: 'Tides' },
          { code: true, text: 'print("```")' },
        ],
        footer: {
          model: 'Model',
          elapsedMs: 2400,
          usage: { inputTokens: 25, outputTokens: 8, cacheCreationTokens: 7, cacheReadTokens: 60 },
        },
      },
      { id: 'q', at: null, from: 'you', segments: [{ code: false, text: 'Check tides' }] },
    ],
    [],
  );
  const reply = items[1];
  if (!reply) throw new Error('missing reply');
  expect(messageText(reply)).toBe('Tides\n\n````\nprint("```")\n````');
  expect(footerText(reply)).toBe('Model · 2.4s\n100 tokens');
  const pinned = (key: string) => key === reply.key;
  expect(matches(items, 'TIDES', pinned, false)).toHaveLength(2);
  expect(matches(items, 'TIDES', pinned, true).map((m) => m.index)).toEqual([1]);
  expect(matches(items, '', pinned, false)).toEqual([]);
});

test('Find includes the collapsed work summary and the steps inside it', () => {
  const items = chatItems(
    [],
    [],
    ['pwd', 'ls'].map((target) => ({
      type: 'tool',
      id: target,
      kind: 'command',
      name: 'Bash',
      target,
      newer: 0,
      status: 'done',
    })),
  );
  for (const term of ['commands', 'pwd']) {
    expect(matches(items, term, () => false, false)).toHaveLength(1);
  }
});
