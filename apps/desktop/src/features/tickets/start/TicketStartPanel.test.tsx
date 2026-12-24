// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import {
  button,
  choose,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  renderWithMesa,
} from '@/lib/testing';
import type { StartTicket } from './startOptions';
import { TicketStartPanel } from './TicketStartPanel';

const LC_2: StartTicket = {
  key: 'LC-2',
  id: 'jira:LC-2',
  site: 'cloud-1',
  label: 'LC-2',
  provider: 'jira',
  several: false,
  progresses: true,
  trackerName: 'Jira',
  url: 'https://lantern-cove.atlassian.net/browse/LC-2',
  summary: 'Show the next high tide',
  mine: false,
};
const words = (calls: string[][]) => calls.map((args) => args.slice(1).join(' '));

/** The start of LC-2, or of `ticket`, whose every step runs. */
async function startable(
  answers: Record<string, (args: string[]) => unknown> = {},
  ticket: StartTicket = LC_2,
) {
  const opened: string[] = [];
  const fake = fakeBridge({
    'tickets assign': () => envelope({ key: 'LC-2', assignee: 'Rowan Tide', receipt: null }),
    prompts: () =>
      envelope([
        { name: 'Ticket flow', text: '/goal Deliver the ticket below.' },
        { name: 'Hotfix flow', text: '/goal Fix it fast.' },
      ]),
    import: () => envelope({ project: 'lantern-cove', items: [], receipt: null }),
    'import goal': () =>
      envelope({
        source: 'jira',
        id: 'LC-2',
        title: 'LC-2: Show',
        goal: '/goal Fix it fast.\n\nWork on LC-2',
      }),
    open: () => envelope({ id: 'bbbbbbbb', project: 'lantern-cove', receipt: null }),
    ...answers,
  });
  const byTestId = await renderWithMesa(
    <TicketStartPanel
      project="lantern-cove"
      ticket={ticket}
      defaults={{ notes: false, assign: true, progress: false, start: 'worktree' }}
      prompt="Ticket flow"
      onChanged={() => {}}
      onSession={(id) => opened.push(id)}
    />,
    fake.bridge,
  );
  const started = () => words(fake.calls).filter((w) => /^(tickets assign|import|open)/.test(w));
  return { ...fake, byTestId, opened, started };
}

test('Start goal starts at once with the project defaults, then opens the session on its own', async () => {
  const { byTestId, opened, started } = await startable();
  expect(byTestId('start-summary')[0]?.textContent).toBe(
    'Runs in a new worktree on lc-2-show-the-next-high-tide, your rules: Ticket flow',
  );
  // Assign to me is a check in view, not only under Options.
  const assign = document.getElementById('bar-assign');
  expect(assign?.closest('label')?.textContent).toBe('Assign LC-2 to me');
  expect(assign?.getAttribute('aria-checked')).toBe('true');
  await click(assign ?? undefined);
  expect(document.getElementById('bar-assign')?.getAttribute('aria-checked')).toBe('false');
  await click(document.getElementById('bar-assign') ?? undefined);
  await click(byTestId('start-goal')[0]);
  expect(started()).toEqual([
    'tickets assign --site=cloud-1 -- jira:LC-2',
    'import --project lantern-cove --no-notes -- https://lantern-cove.atlassian.net/browse/LC-2',
    'import goal --project lantern-cove --prompt=Ticket flow --as=goal -- LC-2',
    'open --from=LC-2 --exact-goal --no-parent --goal=/goal Fix it fast.\n\nWork on LC-2 --worktree -- lantern-cove',
  ]);
  expect(byTestId('start-progress')[0]?.textContent).toContain(
    'Start the goal in a new worktree on lc-2-show-the-next-high-tide',
  );
  // The session opens on its own once every step is done, and only once.
  expect(opened).toEqual(['bbbbbbbb']);
  await click(button('Open session'));
  expect(opened).toEqual(['bbbbbbbb', 'bbbbbbbb']);
});

test('a start whose step fails opens nothing and offers Back', async () => {
  const { byTestId, opened } = await startable({
    open: () => failure('tmux is not running', 'internal'),
  });
  await click(byTestId('start-goal')[0]);
  expect(byTestId('start-progress')[0]?.textContent).toContain('Back');
  expect(opened).toEqual([]);
});

test('Move to In Progress, switched on in Options, moves the ticket after assigning; a failed move still starts', async () => {
  const { byTestId, calls, opened } = await startable({
    'tickets defaults': () =>
      envelope({ notes: false, assign: true, progress: true, start: 'worktree' }),
    'tickets progress': () => failure('Jira needs reconnecting to allow this', 'invalid_config'),
  });
  await click(byTestId('start-options')[0]);
  const progress = document.getElementById('start-progress');
  expect(progress?.closest('div')?.textContent).toContain('Move to In Progress');
  expect(progress?.getAttribute('aria-checked')).toBe('false');
  await click(progress ?? undefined);
  expect(words(calls)).toContain('tickets defaults --progress on -- lantern-cove');
  await click(byTestId('start-goal')[0]);
  const steps = words(calls).filter((w) => /^(tickets (assign|progress)|import --|open)/.test(w));
  expect(steps).toEqual([
    'tickets assign --site=cloud-1 -- jira:LC-2',
    'tickets progress --site=cloud-1 -- jira:LC-2',
    'import --project lantern-cove --no-notes -- https://lantern-cove.atlassian.net/browse/LC-2',
    'open --from=LC-2 --exact-goal --no-parent --goal=/goal Fix it fast.\n\nWork on LC-2 --worktree -- lantern-cove',
  ]);
  expect(document.body.textContent).toContain('Jira needs reconnecting to allow this');
  expect(opened).toEqual(['bbbbbbbb']);
});

test('Start session and Investigate each build their own goal', async () => {
  for (const as of ['session', 'investigate']) {
    const { byTestId, started } = await startable();
    await click(byTestId(`start-${as}`)[0]);
    expect(started()).toContain(
      `import goal --project lantern-cove --prompt=Ticket flow --as=${as} -- LC-2`,
    );
  }
});

test('Options changes the start first, and keeps each change as the project default for every ticket', async () => {
  const saved = [{ name: 'Ticket flow', text: '/goal Deliver the ticket below.' }];
  const { byTestId, calls, started } = await startable({
    'tickets defaults': () => envelope({ notes: false, assign: true, start: 'checkout' }),
    'tickets prompt': () => envelope({ project: 'lantern-cove', prompt: 'Tidy flow' }),
    prompts: () => envelope(saved),
    'prompts save': (args) => {
      saved.push({ name: String(args.at(-2)), text: String(args.at(-1)) });
      return envelope(saved.at(-1));
    },
  });
  await click(byTestId('start-options')[0]);
  const sheet = () => byTestId('start-sheet')[0]?.textContent ?? '';
  expect(sheet()).toContain('Assign LC-2 to me');
  expect(sheet()).toContain('Its own checkout, on the branch lc-2-show-the-next-high-tide');
  await click(button('Main checkout'));
  expect(sheet()).toContain("The project's own checkout");
  expect(words(calls)).toContain('tickets defaults --start checkout -- lantern-cove');

  // New prompt writes one here, saves it, and picks it.
  const prompt = () => document.getElementById('start-prompt') as HTMLSelectElement;
  await choose(prompt(), ' new');
  const form = byTestId('new-prompt-form')[0] as HTMLElement;
  await fill(form.querySelector<HTMLInputElement>('[aria-label="Prompt name"]'), 'Tidy flow');
  await fill(
    form.querySelector<HTMLTextAreaElement>('[aria-label="Prompt text"]'),
    'Small commits.',
  );
  await click(button('Save prompt'));
  expect(words(calls)).toContain('prompts save -- Tidy flow Small commits.');
  expect(byTestId('new-prompt-form')).toHaveLength(0);
  expect(prompt().value).toBe('Tidy flow');
  expect(words(calls)).toContain('tickets prompt --project lantern-cove -- Tidy flow');

  // The preview shows each start's own prompt, with your rules after it.
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="radio"]')].find(
      (b) => b.textContent === 'Investigate',
    ),
  );
  expect(byTestId('start-preview')[0]?.textContent).toMatch(
    /^Investigate LC-2[\s\S]*My rules:\nSmall commits\.$/,
  );
  await click(byTestId('start-investigate').at(-1));
  expect(started()).toContain(
    'import goal --project lantern-cove --prompt=Tidy flow --as=investigate -- LC-2',
  );
  expect(started().at(-1)).toBe(
    'open --from=LC-2 --exact-goal --no-parent --goal=/goal Fix it fast.\n\nWork on LC-2 -- lantern-cove',
  );
});

test('an issue in a tracker with no status to move to has no Move to In Progress, and starting adds the person', async () => {
  const { byTestId } = await startable({}, { ...LC_2, several: true, progresses: false });
  expect(document.getElementById('bar-assign')?.closest('label')?.textContent).toBe(
    'Add me to LC-2',
  );
  await click(byTestId('start-options')[0]);
  expect(byTestId('start-sheet')[0]?.textContent).toContain('Write notes first');
  expect(document.getElementById('start-progress')).toBeNull();
});
