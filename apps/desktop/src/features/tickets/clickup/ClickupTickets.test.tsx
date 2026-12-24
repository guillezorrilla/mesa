// @vitest-environment happy-dom
import type { ListedTicket } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { TaskPanel } from '@/features/tasks/panel/TaskPanel';
import { click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { FollowClickupDialog } from '../follow/clickup/FollowClickupDialog';

const sprint = { name: 'Sprint 18', describe: 'Harbor ops / Q4 roadmap, assigned to me' };

const TICKET: ListedTicket = {
  id: 'clickup:DOCK-116',
  provider: 'clickup',
  key: 'DOCK-116',
  summary: 'Get two quotes for 24 mm lines',
  status: 'to do',
  category: 'new',
  color: '#87909e',
  parent: '86a3',
  assignee: 'Mira Keel',
  assignees: [{ id: '102', name: 'Mira Keel' }],
  url: 'https://app.clickup.com/t/ws-1/DOCK-116',
  mine: false,
  scope: { id: 'clickup:ws-1/s1', name: 'Harbor ops' },
  sprint: null,
  epic: null,
  sessions: [],
};
const shown = envelope({
  id: 'clickup:DOCK-116',
  provider: 'clickup',
  key: 'DOCK-116',
  summary: 'Get two quotes for 24 mm lines',
  status: 'to do',
  category: 'new',
  color: '#87909e',
  assignee: { name: 'Mira Keel', accountId: '102' },
  assignees: [
    { name: 'Mira Keel', accountId: '102' },
    { name: 'Ash Pier', accountId: '103' },
  ],
  priority: 'Low',
  priorityColor: '#87909e',
  labels: [{ name: 'purchasing', color: '#4466ff' }],
  due: '2026-10-13T12:00:00.000Z',
  path: ['Harbor ops', 'Q4 roadmap', 'Sprint 18'],
  parent: { key: 'DOCK-115', summary: 'Order spare mooring lines' },
  description: 'Ask the **usual** chandler and one other.',
  comments: [{ author: 'Ash Pier', created: '2026-09-23T10:00:00Z', markdown: 'Note lead time.' }],
  url: 'https://app.clickup.com/t/ws-1/DOCK-116',
  mine: false,
  sessions: [],
});
const workspaces = [
  {
    id: 'ws-1',
    name: 'Lantern Cove',
    spaces: [
      {
        id: 's1',
        name: 'Harbor ops',
        color: '#7b68ee',
        folders: [
          {
            id: 'f1',
            name: 'Q4 roadmap',
            lists: [
              { id: 'l1', name: 'Sprint 18', tasks: 14 },
              { id: 'l3', name: 'Backlog', tasks: 41 },
            ],
          },
        ],
        lists: [{ id: 'l2', name: 'Inbox', tasks: 0 }],
      },
    ],
  },
];
const button = (label: string) =>
  [...document.querySelectorAll<HTMLElement>('button, a, [role="menuitem"], [role="radio"]')].find(
    (item) => item.textContent?.trim() === label || item.getAttribute('aria-label') === label,
  );
const words = (calls: string[][]) => calls.map((args) => args.slice(1).join(' '));

beforeEach(() => {
  localStorage.clear();
  document.addEventListener(
    'click',
    (event) => {
      if ((event.target as Element).closest?.('a[target="_blank"]')) event.preventDefault();
    },
    true,
  );
});

test("a ClickUp task's panel shows its assignees, priority, tags, due date, List and parent, and adds the person", async () => {
  const { bridge, calls } = fakeBridge({
    'tickets show': () => shown,
    'tickets assign': () => envelope({ key: 'DOCK-116', assignee: 'Rowan Tide', receipt: null }),
  });
  const byTestId = await renderWithMesa(
    <TaskPanel
      open
      ticket={TICKET}
      room={0}
      projects={[]}
      onChanged={() => {}}
      onSession={() => {}}
      onClose={() => {}}
    />,
    bridge,
  );
  const panel = byTestId('task-panel')[0];
  expect(words(calls)).toContain('tickets show -- clickup:DOCK-116');
  // The status icon wears ClickUp's own color.
  expect(byTestId('ticket-status')[0]?.querySelector('svg')?.style.color).toBe('#87909e');
  // The tracker icon sits by the id; the parent line above the title.
  expect(panel?.querySelector('svg + .font-mono')?.textContent).toBe('DOCK-116');
  expect(panel?.textContent).toContain(
    'Subtask of DOCK-115Order spare mooring linesGet two quotes for 24 mm lines',
  );
  expect(panel?.textContent).toContain(
    'PriorityLowTagspurchasingDue dateOct 13ListHarbor ops/Q4 roadmap/Sprint 18',
  );
  expect(panel?.textContent).toContain('MKMira KeelAPAsh PierAssign to me');
  expect(panel?.textContent).toContain('Ask the usual chandler and one other.');
  expect(panel?.textContent).toContain('Note lead time.');
  await click(button('Assign to me'));
  expect(words(calls)).toContain('tickets assign -- clickup:DOCK-116');
});

test('a ClickUp view picks a List from the tree, or a whole Folder, with a live count', async () => {
  const { bridge, calls } = fakeBridge({
    'tickets views': () =>
      envelope([
        {
          ...sprint,
          provider: 'clickup',
          workspace: 'ws-1',
          kind: 'list',
          id: 'l1',
          following: ['lantern-cove'],
        },
      ]),
    'tickets locations': () => envelope({ workspaces }),
    'tickets saved-views': () =>
      envelope({
        views: [
          {
            id: 'v-mine',
            name: 'My open tasks',
            type: 'list',
            workspace: 'ws-1',
            where: 'Everything',
          },
          {
            id: 'v-board',
            name: 'Dock sprint board',
            type: 'board',
            workspace: 'ws-1',
            where: 'Harbor ops',
          },
        ],
      }),
    'tickets preview': () =>
      envelope({ describe: 'x', jql: 'GET /v2/list/l1/task?subtasks=true', count: 6, more: false }),
    'tickets views add': () => envelope({ name: 'Q4 roadmap', describe: 'x' }),
  });
  const byTestId = await renderWithMesa(
    <FollowClickupDialog onFollowed={() => {}} onCancel={() => {}} />,
    bridge,
  );
  const dialog = () => byTestId('follow-view-dialog')[0]?.textContent ?? '';
  expect(dialog()).toContain(
    'New ClickUp viewSaved for Tasks. Manage views says which projects follow it',
  );
  expect(dialog()).toContain('Only tasks assigned to me');
  expect(dialog()).toContain('Hide closed tasks');
  // The first List is picked, its Space and Folder open.
  const selected = () =>
    document.querySelector('[role="treeitem"][aria-selected="true"]')?.textContent;
  expect(selected()).toBe('Sprint 1814');
  expect(words(calls)).toContain(
    'tickets preview --provider clickup --workspace ws-1 --list l1 --everyone',
  );
  expect(dialog()).toContain('6 tasks right now, subtasks included, shown as "Sprint 18 2".');

  // A Folder follows every List inside it; the search narrows the tree.
  const node = (name: string) =>
    byTestId('clickup-node').find((n) => n.textContent?.startsWith(name));
  expect(node('Q4 roadmap')?.textContent).toBe('Q4 roadmapfolder2 Lists');
  await click(node('Q4 roadmap'));
  expect(words(calls)).toContain(
    'tickets preview --provider clickup --workspace ws-1 --folder f1 --everyone',
  );
  const search = document.querySelector<HTMLInputElement>(
    'input[aria-label="Search Spaces, Folders and Lists"]',
  );
  await act(async () => {
    if (!search) return;
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
    set?.call(search, 'back');
    search.dispatchEvent(new Event('input', { bubbles: true }));
  });
  expect(byTestId('clickup-node').map((n) => n.textContent)).toEqual([
    'HHarbor opsspace3 Lists',
    'Q4 roadmapfolder2 Lists',
    'Backlog41',
  ]);
  await click(byTestId('confirm-follow-view')[0]);
  expect(words(calls)).toContain(
    'tickets views add --provider clickup --workspace ws-1 --folder f1 --everyone -- Q4 roadmap',
  );
});

test('the Saved view tab lists the views with their type and where they are kept', async () => {
  const { bridge, calls } = fakeBridge({
    'tickets views': () => envelope([]),
    'tickets locations': () => envelope({ workspaces }),
    'tickets saved-views': () =>
      envelope({
        views: [
          {
            id: 'v-mine',
            name: 'My open tasks',
            type: 'list',
            workspace: 'ws-1',
            where: 'Everything',
          },
          {
            id: 'v-board',
            name: 'Dock sprint board',
            type: 'board',
            workspace: 'ws-1',
            where: 'Harbor ops',
          },
          {
            id: 'v-map',
            name: 'Berth plan',
            type: 'mind_map_view',
            workspace: 'ws-1',
            where: 'Harbor ops',
          },
        ],
      }),
    'tickets preview': () => envelope({ describe: 'x', jql: null, count: 3, more: false }),
  });
  const byTestId = await renderWithMesa(
    <FollowClickupDialog onFollowed={() => {}} onCancel={() => {}} />,
    bridge,
  );
  await click(button('Saved view'));
  const views = document.querySelector('[role="radiogroup"][aria-label="Saved views"]');
  expect(views?.textContent).toBe(
    'listMy open tasksin EverythingboardDock sprint boardin Harbor opsmind map viewBerth planin Harbor ops',
  );
  expect(words(calls)).toContain(
    'tickets preview --provider clickup --workspace ws-1 --view v-mine --everyone',
  );
  await click(document.querySelector<HTMLElement>('#clickup-view-v-board') ?? undefined);
  expect(words(calls)).toContain(
    'tickets preview --provider clickup --workspace ws-1 --view v-board --everyone',
  );
  expect(byTestId('follow-view-dialog')[0]?.textContent).toContain(
    '3 tasks right now, subtasks included, shown as "Dock sprint board".',
  );
});
