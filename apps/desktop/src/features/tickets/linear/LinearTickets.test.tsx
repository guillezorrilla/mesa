// @vitest-environment happy-dom
import type { ListedTicket } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { TaskPanel } from '@/features/tasks/panel/TaskPanel';
import { click, envelope, failure, fakeBridge, renderWithMesa } from '@/lib/testing';
import { FollowLinearDialog } from '../follow/linear/FollowLinearDialog';

const HARBOUR = { id: 'team-har', key: 'HAR', name: 'Harbour', color: '#5e6ad2' };
const PIER = { id: 'team-pier', key: 'PIER', name: 'Pier' };

/** The start of a day where the test runs: Linear's cycles turn at the team's midnight. */
const midnight = (month: number, day: number) => new Date(2026, month - 1, day).toISOString();

const TICKET: ListedTicket = {
  id: 'linear:HAR-21',
  provider: 'linear',
  key: 'HAR-21',
  summary: 'Berth map flickers when a booking changes',
  status: 'Todo',
  category: 'new',
  priority: 'Urgent',
  url: 'https://linear.app/lantern-cove/issue/HAR-21',
  mine: false,
  scope: { id: 'linear:team-har', key: 'HAR', name: 'Harbour' },
  sprint: null,
  epic: null,
  sessions: [],
};
const shown = envelope({
  id: 'linear:HAR-21',
  provider: 'linear',
  key: 'HAR-21',
  summary: 'Berth map flickers when a booking changes',
  status: 'Todo',
  category: 'new',
  priority: 'Urgent',
  priorityLevel: 1,
  labels: [{ name: 'Bug', color: '#eb5757' }],
  cycle: {
    id: 'cycle-4',
    name: 'Cycle 4',
    startsAt: midnight(10, 6),
    endsAt: midnight(10, 20),
  },
  estimate: 2,
  project: 'Dashboard polish',
  team: 'Harbour',
  description: 'Patch only the **berth** that changed.',
  comments: [
    { author: 'Mira Keel', created: '2026-10-09T10:00:00Z', markdown: 'Repro: book berth 12.' },
  ],
  url: 'https://linear.app/lantern-cove/issue/HAR-21',
  mine: false,
  sessions: [],
});
const button = (label: string) =>
  [...document.querySelectorAll<HTMLElement>('button, a, [role="radio"]')].find(
    (item) => item.textContent?.trim() === label || item.getAttribute('aria-label') === label,
  );
const words = (calls: string[][]) => calls.map((args) => args.slice(1).join(' '));

beforeEach(() => {
  localStorage.clear();
});

test("a Linear issue's panel shows its fields and assigns the person", async () => {
  const { bridge, calls } = fakeBridge({
    'tickets show': () => shown,
    'tickets assign': () => envelope({ key: 'HAR-21', assignee: 'Rowan Tide', receipt: null }),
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
  expect(words(calls)).toContain('tickets show -- linear:HAR-21');
  // The tracker icon sits by the identifier.
  expect(panel?.querySelector('svg + .font-mono')?.textContent).toBe('HAR-21');
  expect(panel?.textContent).toContain(
    'PriorityUrgentLabelsBugCycleCycle 4Oct 6 to Oct 19Estimate2 pointsProjectDashboard polish',
  );
  expect(panel?.textContent).toContain('?UnassignedAssign to me');
  expect(panel?.textContent).toContain('Patch only the berth that changed.');
  expect(panel?.textContent).toContain('Repro: book berth 12.');
  await click(button('Assign to me'));
  expect(words(calls)).toContain('tickets assign -- linear:HAR-21');
});

test('a Linear view picks a team, then its cycle, a project or a saved view, with a live count', async () => {
  const { bridge, calls } = fakeBridge({
    'tickets views': () => envelope([]),
    'tickets teams': () => envelope([HARBOUR, PIER]),
    'tickets team': (args) => {
      const team = String(args.at(-1)) === 'team-pier' ? PIER : HARBOUR;
      return envelope({
        team,
        cycles: {
          current: {
            id: 'c4',
            name: 'Cycle 4',
            startsAt: midnight(10, 6),
            endsAt: midnight(10, 20),
          },
          next: {
            id: 'c5',
            name: 'Cycle 5',
            startsAt: midnight(10, 20),
            endsAt: midnight(11, 3),
          },
        },
        projects: [
          { id: 'p1', name: 'Mooring alerts', lead: 'Mira Keel', progress: 0.64 },
          { id: 'p2', name: 'Dashboard polish', progress: 0.3 },
        ],
        views: [{ id: 'v1', name: 'Needs triage', shared: false }],
      });
    },
    'tickets preview': () =>
      envelope({
        describe: 'x',
        jql: 'issues(filter: {})',
        count: 16,
        more: false,
        sprints: ['Cycle 4'],
      }),
    'tickets views add': () => envelope({ name: 'Mooring alerts', describe: 'x' }),
  });
  const byTestId = await renderWithMesa(
    <FollowLinearDialog onFollowed={() => {}} onCancel={() => {}} />,
    bridge,
  );
  const dialog = () => byTestId('follow-view-dialog')[0]?.textContent ?? '';
  expect(dialog()).toContain(
    'New Linear viewSaved for Tasks. Manage views says which projects follow it',
  );
  // 1 Team: the first is picked; 2 What to follow: its current cycle, with dates.
  expect(byTestId('linear-teams')[0]?.textContent).toBe('HARHarbourPIERPier');
  expect(dialog()).toContain('Current cycleCycle 4, Oct 6 to Oct 19');
  expect(dialog()).toContain('Next cycleCycle 5, Oct 20 to Nov 2');
  expect(dialog()).toContain('When a cycle ends, the view moves to the next one on its own.');
  expect(dialog()).toContain('Only issues assigned to me');
  expect(dialog()).toContain('Hide completed and canceled');
  expect(words(calls)).toContain(
    'tickets preview --provider linear --team team-har --cycle current --everyone',
  );
  expect(dialog()).toContain('16 issues right now, shown as "Harbour cycle".');
  expect(dialog()).toContain('Advanced: the filter Mesa sends');

  await click(document.getElementById('linear-cycle-next') ?? undefined);
  expect(words(calls)).toContain(
    'tickets preview --provider linear --team team-har --cycle next --everyone',
  );
  expect(dialog()).toContain('shown as "Harbour next cycle".');

  // Project: its lead and progress; the first is picked.
  await click(button('Project'));
  expect(dialog()).toContain('Mooring alertsLead Mira Keel64%');
  expect(words(calls)).toContain(
    'tickets preview --provider linear --linear-project p1 --everyone',
  );
  await click(button('Saved view'));
  expect(dialog()).toContain('Needs triageYour view');
  expect(words(calls)).toContain('tickets preview --provider linear --view v1 --everyone');
  await click(button('Project'));
  await click(byTestId('confirm-follow-view')[0]);
  expect(words(calls)).toContain(
    'tickets views add --provider linear --linear-project p1 --everyone -- Mooring alerts',
  );
});

test("a Linear view says why teams or a team's work did not read, and Connect or Try again reads them", async () => {
  let connected = false;
  let workFails = true;
  const linear = { id: 'linear', label: 'Linear', connected, status: 'disconnected' };
  const { bridge, calls } = fakeBridge({
    'tickets views': () => envelope([]),
    'tickets teams': () =>
      connected
        ? envelope([HARBOUR])
        : {
            ok: false,
            error: {
              code: 'not_found',
              message: 'Linear is not connected: run mesa sources connect linear',
              details: { connect: 'linear' },
            },
          },
    'tickets team': () =>
      workFails
        ? failure('Linear is rate limiting Mesa: try again in a minute', 'internal')
        : envelope({ team: HARBOUR, cycles: {}, projects: [], views: [] }),
    'tickets preview': () => envelope({ describe: 'x', jql: null, count: 0, more: false }),
    'sources list': () => envelope({ sources: [linear] }),
    'sources connect': () => {
      connected = true;
      return envelope({ ...linear, connected: true, status: 'connected' });
    },
  });
  const byTestId = await renderWithMesa(
    <FollowLinearDialog onFollowed={() => {}} onCancel={() => {}} />,
    bridge,
  );
  expect(byTestId('source-error')[0]?.textContent).toContain('Linear is not connected');
  await click(button('Connect'));
  expect(words(calls)).toContain('sources connect linear');
  expect(byTestId('linear-teams')[0]?.textContent).toBe('HARHarbour');
  expect(byTestId('source-error')[0]?.textContent).toContain('Linear is rate limiting Mesa');
  workFails = false;
  await click(button('Try again'));
  expect(byTestId('source-error')).toHaveLength(0);
  // Try again reads again inside the dialog: it does not submit it.
  expect(words(calls).filter((w) => w.startsWith('tickets views add'))).toEqual([]);
  expect(byTestId('follow-view-dialog')[0]?.textContent).toContain('No active cycle yet');
});
