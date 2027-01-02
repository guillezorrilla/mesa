import { callResults } from '@mesa/core/phone';
import { expect, test } from 'vitest';
import { entryLine, itemLook, openAsk } from './itemLook';

const at = '2026-12-01T10:00:00.000Z';
const item = (fields: object) =>
  callResults['bot-item'].parse({
    id: 't1',
    number: 4,
    title: 'Pay button',
    group: 'inProgress',
    state: 'running',
    needs: [],
    dependencies: [],
    links: [],
    workers: [],
    activity: [],
    earlier: 0,
    ...fields,
  });

test('an item reads as its state, and as waiting on the person first', () => {
  expect(itemLook(item({}))).toEqual({ words: 'In progress', color: 'bg-state-working' });
  const asks = item({
    needs: [
      { kind: 'prompt', text: 'Asks permission', session: 'work0001' },
      { kind: 'gate', id: 'g1', text: 'Which unit?', options: ['metres', 'feet'] },
    ],
  });
  expect(itemLook(asks).words).toBe('Needs you');
  expect(openAsk(asks)?.id).toBe('g1');
  const two = { needs: [...asks.needs, { kind: 'question', id: 'q1', text: 'Which table?' }] };
  expect(openAsk(two, 'q1')?.id).toBe('q1');
  expect(openAsk(two, 'gone')?.id).toBe('g1');
  expect(openAsk(item({ needs: [{ kind: 'handed', text: '' }] }))).toBeUndefined();
  expect(itemLook(item({ group: 'closed', state: 'succeeded' })).words).toBe('Done');
  expect(itemLook(item({ state: 'of-a-newer-mac' })).words).toBe('of-a-newer-mac');
});

test('its history is read in words, and what a newer Mac adds to it is left out', () => {
  const { activity } = item({
    activity: [
      { at, kind: 'comment', by: 'person', text: 'Use metres' },
      { at, kind: 'painted' },
      { at, kind: 'started', worker: 'work0001', workerName: 'Pay worker' },
      { at, kind: 'link', url: 'https://github.com/tide/web/pull/12' },
    ],
  });
  expect(activity.map(entryLine)).toEqual([
    { line: 'You commented on this item', said: 'Use metres' },
    { line: 'Started Pay worker', said: undefined },
    { line: 'Linked web#12 to this item', said: undefined },
  ]);
});
