// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import {
  button,
  choose,
  click,
  envelope,
  fakeBridge,
  PROJECTS,
  renderWithMesa,
} from '@/lib/testing';
import { TicketSettingsDialog } from './TicketSettingsDialog';

const REPO = 'harbor-co/harbor-api';

/** What lantern-cove, tracking `tracker`, follows and starts with. */
const listOf = (tracker: string | null, views: object[]) =>
  envelope({
    project: 'lantern-cove',
    tracker,
    prompt: null,
    projectPrompt: null,
    defaults: { notes: false, assign: true, progress: false, start: 'worktree', kind: 'session' },
    views,
    tickets: [],
  });
const source = (id: string, label: string, status: string) => ({
  id,
  label,
  connected: status !== 'disconnected',
  status,
});
const words = (calls: string[][]) => calls.map((args) => args.slice(1).join(' '));

test('Ticket settings change where a project tracks work, and say the old views stay and how to go back', async () => {
  let tracker = 'jira';
  const sprint = {
    name: 'sprint',
    describe: 'Current sprint of board Tide team',
    sprints: ['Tide 7'],
  };
  const { bridge, calls } = fakeBridge({
    tickets: () =>
      tracker === 'jira'
        ? listOf('jira', [sprint])
        : listOf('github', [{ name: 'harbor-api', describe: 'x' }]),
    prompts: () => envelope([]),
    'tickets defaults': () => envelope({}),
    'tickets views': () =>
      envelope([
        { ...sprint, provider: 'jira', following: ['lantern-cove'] },
        {
          name: 'harbor-api',
          provider: 'github',
          repo: REPO,
          describe: 'x',
          following: ['lantern-cove'],
        },
      ]),
    'sources list': () =>
      envelope({
        sources: [
          source('atlassian', 'Atlassian', 'connected'),
          source('github', 'GitHub', 'disconnected'),
        ],
      }),
    'tickets repos': () => envelope({ repos: [], install: 'https://github.com/apps/x' }),
    'tickets tracker': (args) => {
      tracker = String(args.at(-1));
      return envelope({ project: 'lantern-cove', tracker });
    },
  });
  const byTestId = await renderWithMesa(
    <TicketSettingsDialog projects={PROJECTS.slice(0, 1)} onClose={() => {}} />,
    bridge,
  );
  expect(byTestId('ticket-settings')[0]?.textContent).toContain(
    'Tracks work in Jira1 followed viewChange',
  );
  // What the start chooser does not ask is set here.
  await choose(document.getElementById('ticket-kind') ?? undefined, 'goal');
  await click(document.getElementById('ticket-progress') ?? undefined);
  expect(words(calls)).toContain('tickets defaults --as goal -- lantern-cove');
  expect(words(calls)).toContain('tickets defaults --progress on -- lantern-cove');
  await click(button('Change'));
  const dialog = () => byTestId('switch-tracker-dialog')[0]?.textContent ?? '';
  expect(dialog()).toContain('Change where lantern-cove tracks work');
  expect(dialog()).toContain('GitHub IssuesNot connected: sign in from Tasks');
  expect(byTestId('switch-note')[0]?.textContent).toBe(
    'Your 1 Jira view stays saved. lantern-cove stops following them and follows GitHub instead, starting with the 1 GitHub repo you followed before.' +
      'To go back, choose Jira here again: its views return as they were. Sessions already started keep running.',
  );
  await click(byTestId('confirm-switch-tracker')[0]);
  expect(words(calls)).toContain('tickets tracker -- lantern-cove github');
  expect(byTestId('ticket-settings')[0]?.textContent).toContain(
    'Tracks work in GitHub Issues1 followed repoChange',
  );
});

test('a project with no tracker yet chooses one there', async () => {
  let tracker: string | null = null;
  const { bridge } = fakeBridge({
    tickets: () => listOf(tracker, []),
    prompts: () => envelope([]),
    'tickets views': () => envelope([]),
    'tickets tracker': (args) => {
      tracker = String(args.at(-1));
      return envelope({ project: 'lantern-cove', tracker });
    },
  });
  const byTestId = await renderWithMesa(
    <TicketSettingsDialog projects={PROJECTS.slice(0, 1)} onClose={() => {}} />,
    bridge,
  );
  const settings = () => byTestId('ticket-settings')[0]?.textContent;
  expect(settings()).toContain('No tracker yet');
  await click(button('Choose'));
  // Nothing is left behind, so nothing says what stays.
  expect(byTestId('switch-note')).toHaveLength(0);
  await click(button('Use Jira'));
  expect(settings()).toContain('Tracks work in Jira0 followed views');
});
