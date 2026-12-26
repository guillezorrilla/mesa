import type { ListedTicket, TicketScope, TrackerTickets } from '@mesa/core';
import { envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { TasksScreen } from './TasksScreen';

export const HARBOUR: TicketScope = { id: 'jira:s1/1', key: 'HBR', name: 'Harbour', site: 'Tide' };
const DOCS: TicketScope = { id: 'linear:t1', key: 'FRN', name: 'Docs' };
const GUEST: TicketScope = { id: 'jira:s1/board/12', name: 'Guest', kind: 'board' };
const API: TicketScope = { id: 'jira:s1/board/13', name: 'API', kind: 'board' };

export const ticket = (
  provider: ListedTicket['provider'],
  key: string,
  summary: string,
  more: Partial<ListedTicket> = {},
): ListedTicket => ({
  id: `${provider}:${key}`,
  provider,
  key,
  summary,
  status: 'To Do',
  category: 'new',
  url: `https://tide.example.com/${key}`,
  mine: false,
  scope: provider === 'linear' ? DOCS : HARBOUR,
  sprint: null,
  epic: null,
  sessions: [],
  ...more,
});
const TICKETS = [
  ticket('jira', 'HBR-1', 'Tide chart shows UTC', {
    status: 'In Review',
    category: 'indeterminate',
    assignee: 'Mira Keel',
    sprint: { id: '7', name: 'Tide 7' },
    epic: { id: '9', name: 'Reliable tides' },
    sessions: [{ id: 'aaaaaaaa', project: 'lantern-cove', state: 'waiting-question' }],
  }),
  ticket('jira', 'HBR-2', 'Berth list drops the last row', {
    sprint: { id: '10', name: 'Tide 10' },
  }),
  ticket('linear', 'FRN-27', 'Changelog page', { assignee: 'mira keel' }),
];
export const entry = (tracker: TrackerTickets['tracker'], more: Partial<TrackerTickets> = {}) => ({
  tracker,
  more: false,
  next: null,
  ...more,
});
const source = (id: string, connected: boolean) => ({
  id,
  label: id,
  connected,
  status: connected ? 'connected' : 'disconnected',
});
const PROJECTS = ['lantern-cove', 'basalt'].map((name) => ({
  name,
  label: name,
  path: `/src/${name}`,
  exists: true,
  hidden: false,
})) as unknown as Parameters<typeof TasksScreen>[0]['projects'];

/** Tasks over TICKETS in Jira and Linear, with GitHub failing and ClickUp never signed in to. */
export async function tasks(answers: Record<string, (args: string[]) => unknown> = {}) {
  const went: string[] = [];
  const { bridge, calls } = fakeBridge({
    tickets: () =>
      envelope({
        trackers: [
          entry('jira', { more: true, next: '{"s1":"p2"}' }),
          entry('github', { error: 'GitHub answered 500' }),
          entry('clickup', { error: 'ClickUp is not connected', connect: 'clickup' }),
          entry('linear'),
        ],
        tickets: TICKETS,
      }),
    'tickets scopes': (args) => {
      const within = args.find((arg) => arg.startsWith('--in='))?.slice(5);
      const scopes = !within
        ? undefined
        : within === HARBOUR.id
          ? [GUEST, API]
          : [{ id: `jira:s1/sprint/${within.slice(-2)}`, name: 'Next up', kind: 'sprint' }];
      return envelope({
        trackers: scopes
          ? [{ tracker: 'jira', scopes, more: false }]
          : [
              { tracker: 'jira', scopes: [HARBOUR], more: false },
              { tracker: 'linear', scopes: [DOCS], more: false },
            ],
      });
    },
    'tickets views': () =>
      envelope([
        {
          name: 'Late tides',
          provider: 'jira',
          describe: 'Saved filter 4',
          following: ['basalt'],
        },
      ]),
    'tickets show': () =>
      envelope({
        labels: [],
        description: 'Show **local** time.',
        comments: [],
        mine: false,
        sessions: [{ id: 'aaaaaaaa', project: 'lantern-cove' }],
      }),
    'sources list': () =>
      envelope({
        sources: [
          source('atlassian', true),
          source('github', true),
          source('clickup', false),
          source('linear', true),
        ],
      }),
    prompts: () => envelope([]),
    ...answers,
  });
  const byTestId = await renderWithMesa(
    <TasksScreen projects={PROJECTS} sessions={[]} onSession={(id) => went.push(id)} />,
    bridge,
  );
  const words = () => calls.map((args) => args.slice(1).join(' '));
  const label = (name: string) =>
    document.querySelector<HTMLElement>(`[aria-label^="${name}"]`) ?? undefined;
  return {
    byTestId,
    went,
    words,
    label,
    groups: () =>
      [...document.querySelectorAll('[role="listbox"] [aria-expanded]')].map((g) => g.textContent),
    rows: () => byTestId('ticket-row').map((row) => row.dataset.ticket),
    listed: () =>
      words()
        .filter((line) => /^tickets( --|$)/.test(line))
        .at(-1),
  };
}
