import { expect, test } from 'vitest';
import { chatItems } from '../chatItems';
import { recentTurns } from './turns';

test('recent turns jump to each prompt and preview only its own final reply', () => {
  const say = (from: 'you' | 'agent', text: string) => ({
    from,
    id: text,
    at: null,
    segments: [{ code: false, text }],
  });
  const items = chatItems(
    [
      say('you', 'Next'),
      say('agent', 'No issues'),
      say('you', '/review'),
      say('agent', '**Ready**\nnow'),
      say('agent', 'Checking'),
      say('you', 'Start'),
      say('agent', 'Earlier'),
    ],
    [{ key: 'local', text: 'Photo caption', photo: true, sending: false }],
  );
  expect(recentTurns(items)).toEqual([
    { key: items[6].key, index: 6, prompt: 'Next', at: null },
    { key: items[4].key, index: 4, prompt: '/review', reply: 'No issues', at: null },
    { key: items[1].key, index: 1, prompt: 'Start', reply: 'Ready now', at: null },
  ]);
});
