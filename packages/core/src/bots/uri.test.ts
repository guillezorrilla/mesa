import { expect, test } from 'vitest';
import { botUri, parseBotUri } from './uri.js';

test('a link to a bot, a group or an item goes round with its profile', () => {
  const profile = "coast!'()* /? #";
  for (const link of [
    { kind: 'bot', id: 'b1' },
    { kind: 'bot-group', id: 'g1~2' },
    { kind: 'bot-item', id: 'aaaaaaaa' },
  ] as const)
    expect(parseBotUri(botUri(link, profile))).toEqual({ ...link, profile });
  expect(parseBotUri('mesa://bot/b1')).toEqual({ kind: 'bot', id: 'b1' });
});

test.each([
  'mesa://bot/',
  'mesa://bot/b1/more',
  'mesa://bot/b1?text=Hello',
  'mesa://bots/b1',
  'mesa://session/aaaaaaaa',
  'https://bot/b1',
])('any other link is none of a bot: %s', (link) => {
  expect(parseBotUri(link)).toBeNull();
});
