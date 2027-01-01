// @vitest-environment happy-dom
import type { BotMemory } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { choose, click, envelope, fill } from '@/lib/testing';
import { button, named, openPage, panel, showPanel } from '../panelTesting';

beforeEach(() => localStorage.clear());

const at = new Date().toISOString();
const line = (number: number, text: string, fits = true) => ({
  number,
  fits,
  text,
  date: '2026-01-02',
  line: `2026-01-02: ${text}`,
});
const memory: BotMemory = {
  bot: 'scout',
  note: 'bots/scout.md',
  lines: [line(1, 'The pier is red', false), line(2, 'Heights are in metres')],
  leftOut: 1,
  archive: 'bots/scout/memory-archive.md',
  archived: [{ ...line(1, 'Heights are in feet'), became: 'replaced on 2026-01-03 by: metres' }],
  changes: [
    {
      id: 'm2',
      at,
      how: 'tidied',
      by: 'upkeep',
      took: [
        {
          text: '2026-01-01: Heights are in feet',
          how: 'replaced',
          to: '2026-01-02: Heights are in metres',
        },
      ],
      gave: [],
      summary: { learned: 2, replaced: 1, merged: 0, moved: 0 },
    },
    { id: 'm1', at, how: 'added', by: 'bot', took: [], gave: ['2026-01-02: The pier is red'] },
  ],
  upkeep: { every: 'off', next: null, last: { at, outcome: 'tidied', change: 'm2' } },
};

async function open(first: BotMemory = memory, later = first) {
  let shown = first;
  const receipt = { receipt: null };
  const saved = () => envelope({ ...shown, ...receipt });
  const page = await showPanel(
    {},
    {
      'bots memory': () => envelope(shown),
      'bots memory edit': saved,
      'bots memory undo': saved,
      'bots memory upkeep': saved,
      'bots memory tidy': saved,
      'bots forget': () => envelope({ line: 2, change: 'm3', ...receipt }),
      'bots remember': () => {
        shown = later;
        return envelope({ line: 3, ...receipt });
      },
    },
  );
  await openPage('Memory');
  return page;
}

test('shows each line, those that no longer fit apart, and the note they are in', async () => {
  const { views } = await open();
  expect(named('Lines')?.textContent).toContain('Heights are in metres');
  expect(named('Lines')?.textContent).not.toContain('The pier is red');
  expect(named('Lines that do not fit')?.textContent).toContain('The pier is red');
  await click(button('Archived'));
  expect(panel()?.textContent).toContain('replaced on 2026-01-03 by: metres');
  await click(button('Open note'));
  expect(views).toEqual([{ kind: 'vault', path: 'bots/scout.md' }]);
  await click(button('Back to settings'));
  await click(button('Back to Scout'));
  expect(named('Bot')).toBeDefined();
});

test('a line is edited and removed by what it said, and the removal undone', async () => {
  const { asked, byTestId } = await open();
  await click(named('Edit: Heights are in metres'));
  await fill(named('Line') as HTMLTextAreaElement, 'Heights are in fathoms');
  await click(button('Save'));
  const was = '--was=2026-01-02: Heights are in metres';
  expect(asked('bots memory edit')).toEqual([
    ['bots', 'memory', 'edit', was, '--', 'scout', '2', 'Heights are in fathoms'],
  ]);
  await click(named('Remove: Heights are in metres'));
  expect(asked('bots forget')).toEqual([['bots', 'forget', was, '--', 'scout', '2']]);
  await click(byTestId('toast-link')[0]);
  expect(asked('bots memory undo')).toEqual([['bots', 'memory', 'undo', '--', 'scout', 'm3']]);
});

test('upkeep is off until it is set, and a tidy-up is reviewed and undone whole', async () => {
  const { asked } = await open();
  const every = named('Tidy up by itself') as HTMLSelectElement;
  expect(every.value).toBe('off');
  await choose(every, 'weekly');
  expect(asked('bots memory upkeep')).toEqual([
    ['bots', 'memory', 'upkeep', '--', 'scout', 'weekly'],
  ]);
  await click(button('Tidy now'));
  expect(asked('bots memory tidy')).toHaveLength(1);
  await click(button('Review'));
  expect(named('History')?.textContent).toContain('2 new, 1 replaced');
  expect(named('History')?.textContent).toContain('Replaced by: Heights are in metres');
  await click(button('Undo', named('History')));
  expect(asked('bots memory undo')).toEqual([['bots', 'memory', 'undo', '--', 'scout', 'm2']]);
});

test('says why a tidy-up did not happen', async () => {
  const last = { at, outcome: 'failed', reason: 'it does not say where line 4 went' } as const;
  await open({ ...memory, upkeep: { every: 'off', next: null, last } });
  expect(panel()?.querySelector('[role="alert"]')?.textContent).toContain('where line 4 went');
});

test('a line that is being edited stays open when another one goes', async () => {
  const lines = [line(1, 'Heights are in metres'), line(2, 'New')];
  const later = { ...memory, leftOut: 0, lines };
  const { asked } = await open(memory, later);
  await click(named('Edit: Heights are in metres'));
  await fill(named('Line') as HTMLTextAreaElement, 'Heights are in fathoms');
  await fill(named('New line') as HTMLInputElement, 'New');
  await click(named('Add line'));
  expect((named('Line') as HTMLTextAreaElement).value).toBe('Heights are in fathoms');
  await click(button('Save'));
  expect(asked('bots memory edit')[0]?.slice(5)).toEqual(['scout', '1', 'Heights are in fathoms']);
});
