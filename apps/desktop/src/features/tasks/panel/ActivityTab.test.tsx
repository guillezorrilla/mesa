// @vitest-environment happy-dom
import type { ListedTicket, TicketChange } from '@mesa/core';
import { expect, test } from 'vitest';
import { button, click, envelope, failure, fakeBridge, renderWithMesa } from '@/lib/testing';
import { TaskPanel } from './TaskPanel';

const TICKET: ListedTicket = {
  id: 'jira:HBR-1',
  provider: 'jira',
  key: 'HBR-1',
  summary: 'Tide chart shows UTC',
  status: 'In Review',
  category: 'indeterminate',
  url: 'https://tide.example.com/browse/HBR-1',
  mine: false,
  scope: { id: 'jira:s1/1', key: 'HBR', name: 'Harbour' },
  sprint: null,
  epic: null,
  sessions: [],
};
const change = (id: string, text: string, more: Partial<TicketChange> = {}): TicketChange => ({
  id,
  at: '2026-12-01T10:00:00.000Z',
  by: 'Mira Keel',
  kind: 'other',
  from: null,
  to: null,
  text,
  ...more,
});

/** The sheet of TICKET, its Activity answered by `activity`. */
async function sheet(activity: (args: string[]) => unknown) {
  const { bridge, calls } = fakeBridge({
    'tickets show': () =>
      envelope({ labels: [], description: 'Show local time.', comments: [], sessions: [] }),
    'tickets activity': activity,
  });
  const byTestId = await renderWithMesa(
    <TaskPanel
      open
      room={0}
      ticket={TICKET}
      projects={[]}
      onChanged={() => {}}
      onSession={() => {}}
      onClose={() => {}}
    />,
    bridge,
  );
  return {
    asked: () =>
      calls.map((args) => args.slice(1).join(' ')).filter((line) => /^tickets activity/.test(line)),
    lines: () => byTestId('ticket-change').map((line) => line.querySelector('p')?.textContent),
    text: () => byTestId('task-panel')[0]?.textContent ?? '',
    byTestId,
    tab: (name: string) =>
      click(
        [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find(
          (t) => t.textContent === name,
        ),
      ),
  };
}
const page = (changes: TicketChange[], next: string | null, more = {}) =>
  envelope({ key: 'HBR-1', id: 'jira:HBR-1', provider: 'jira', changes, next, ...more });

test('Activity is read when it is opened, a line for each change, and older ones on request', async () => {
  let fails = true;
  const { asked, lines, text, tab, byTestId } = await sheet((args) => {
    if (!args.some((arg) => arg === '--after=2'))
      return page(
        [
          change('a', 'moved it from To Do to <b>In Review</b>'),
          change('b', 'linked', { link: { title: 'Longer lock', url: 'https://example.com/14' } }),
        ],
        '2',
      );
    return fails
      ? failure('the network is down', 'internal')
      : page([change('c', 'pinned it')], null);
  });
  expect(asked()).toEqual([]);
  await tab('Activity');
  expect(asked()).toEqual(['tickets activity -- jira:HBR-1']);
  // A tracker's words are text, never markup.
  const newest = [
    'Mira Keel moved it from To Do to <b>In Review</b>',
    'Mira Keel linked Longer lock',
  ];
  expect(lines()).toEqual(newest);
  expect(byTestId('ticket-change')[1]?.querySelector('a')?.href).toBe('https://example.com/14');
  await click(button('Load older changes'));
  expect(text()).toContain('the network is down');
  expect(lines()).toEqual(newest);
  fails = false;
  await click(button('Load older changes'));
  expect(text()).not.toContain('the network is down');
  expect(lines()).toEqual([...newest, 'Mira Keel pinned it']);
  expect(button('Load older changes')).toBeUndefined();
});

test('Activity that fails can be asked again and leaves Conversation as it was; with no changes it says so, or what the tracker does not tell', async () => {
  const answers = [
    () => failure('Jira answered HTTP 500', 'internal'),
    () => page([], null),
    () => page([change('a', 'In doing for 2d', { by: null })], null, { note: 'Not who moved it.' }),
    () => failure('Jira answered HTTP 502', 'internal'),
  ];
  const { text, tab, lines } = await sheet(() => answers.shift()?.());
  await tab('Activity');
  expect(text()).toContain('Its activity did not readJira answered HTTP 500');
  await tab('Conversation');
  expect(text()).toContain('Show local time.');
  await tab('Activity');
  expect(text()).toContain('No changes yet.');
  await tab('Conversation');
  await tab('Activity');
  expect(lines()).toEqual(['In doing for 2d']);
  expect(text()).toContain('Not who moved it.');
  // A later read that fails keeps what was read, and says so.
  await tab('Conversation');
  await tab('Activity');
  expect(text()).toContain('Its newest changes did not readJira answered HTTP 502');
  expect(lines()).toEqual(['In doing for 2d']);
});
