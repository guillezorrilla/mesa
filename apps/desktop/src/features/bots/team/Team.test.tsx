// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import {
  click,
  envelope,
  fakeBridge,
  fill,
  PROJECTS,
  pick,
  renderWithMesa,
  testBot,
} from '@/lib/testing';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { BotDialogs } from '../BotDialogs';
import { BotsContext, useBots } from '../useBots';

beforeEach(() => localStorage.clear());

const member = (role: string, name: string, extra: object = {}) => ({
  role,
  name,
  does: `Is the ${role}`,
  avatar: 'owl-blue',
  agent: 'claude',
  model: null,
  permissionMode: 'trust',
  maxWorkers: 1,
  ...extra,
});
const flag = (args: readonly string[], name: string) =>
  args.find((arg) => arg.startsWith(`--${name}=`))?.slice(name.length + 3);

async function show() {
  const views: WorkspaceView[] = [];
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope([testBot('scout')]),
    'bots groups': ([, , , verb]) =>
      envelope(
        verb
          ? {}
          : {
              groups: [
                {
                  id: 'g1',
                  name: 'Tide team',
                  members: ['scout', 'reef'],
                  lead: 'scout',
                  rules: null,
                  budgetUsdPerWeek: 30,
                  team: true,
                  open: [],
                  lastAt: null,
                },
              ],
            },
      ),
    'bots team': (args) => {
      if (args.includes('remove')) return envelope({ bots: ['scout', 'reef'] });
      const without = flag(args, 'without')?.split(',') ?? [];
      const members = [
        member('lead', 'lead'),
        member('developer', 'developer', {
          // Mesa's default, until the person picks another.
          agent: 'codex',
          maxWorkers: 2,
        }),
        member('tester', 'tester', { problem: 'the tester: needs GitHub' }),
      ].filter(({ role }) => !without.includes(role));
      return envelope({
        made: !args.includes('--dry-run'),
        id: 'g2',
        name: args.at(-1),
        members,
        sharedBudgetUsdPerWeek: 50,
        expectedUsdPerWeek: null,
      });
    },
  });
  function Screen() {
    const bots = useBots({ sessions: [], navigateLatest: (view) => views.push(view) });
    return (
      <BotsContext value={bots}>
        <button
          type="button"
          data-testid="new-team"
          onClick={() => bots.openDialog({ kind: 'team' })}
        />
        <button
          type="button"
          data-testid="settings"
          onClick={() => bots.openDialog({ kind: 'group', id: 'g1' })}
        />
        <BotDialogs projects={PROJECTS} />
      </BotsContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  const team = (verb: string) =>
    calls.filter((args) => args[2] === 'team' && args[3] === verb && !args.includes('--dry-run'));
  return { byTestId, views, team };
}

const settle = () => new Promise((done) => setTimeout(done, 400));

test('a team shows what its bots may do, waits for one that cannot be made, and is made whole', async () => {
  const { byTestId, views, team } = await show();
  await click(byTestId('new-team')[0]);
  await expect.poll(() => byTestId('team-developer').length).toBe(1);
  expect(byTestId('team-dialog')[0]?.textContent).toContain(
    'Works without asking you. Each can run one worker at a time, the developer up to 2.',
  );
  expect(byTestId('team-tester')[0]?.textContent).toContain('needs GitHub');
  const create = () => byTestId('create-team')[0] as HTMLButtonElement;
  expect(create().disabled).toBe(true);
  expect(document.querySelector('[aria-label="Leave out the lead"]')).toBeNull();

  await click(document.querySelector('[aria-label="Leave out the tester"]') as HTMLElement);
  await fill(
    document.querySelector('[aria-label="Name of the developer"]') as HTMLInputElement,
    'Reef',
  );
  // Any role runs on any agent, picked with its model.
  const runsOn = (role: string) => document.getElementById(`team-${role}-agent`) as HTMLElement;
  expect(runsOn('developer').textContent).toContain('Codex');
  await pick(runsOn('lead'), 'GPT-9-Gull');
  await settle();
  await expect.poll(() => create().disabled).toBe(false);
  await click(create());
  await expect.poll(() => views.length).toBe(1);
  expect(views[0]).toEqual({ kind: 'bot-group', id: 'g2' });
  const [made] = team('create');
  expect(made).toContain('--shared');
  expect(made).toContain('--budget=50');
  expect(flag(made ?? [], 'without')).toBe('tester');
  expect(flag(made ?? [], 'names')).toBe('developer=reef');
  expect(flag(made ?? [], 'agents')).toBe('lead=codex:gpt-9-gull');
});

test('a team is removed with its bots unless the person keeps them', async () => {
  const { byTestId, team } = await show();
  await click(byTestId('settings')[0]);
  await click([...document.querySelectorAll('button')].find((b) => b.textContent === 'Remove'));
  expect(byTestId('remove-team-bots')[0]?.getAttribute('aria-checked')).toBe('true');
  await click(byTestId('confirm-remove-group')[0]);
  await expect.poll(() => team('remove').length).toBe(1);
  expect(team('remove')[0]?.slice(4)).toEqual(['--stop', '--', 'g1']);
});
