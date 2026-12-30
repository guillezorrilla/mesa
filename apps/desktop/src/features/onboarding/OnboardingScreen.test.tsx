// @vitest-environment happy-dom
import type { Check, Config, HooksStatus, ProjectRow } from '@mesa/core';
import { expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  profileRow,
  renderWithMesa,
  report,
} from '@/lib/testing';

const check = (name: string, status: Check['status'], extra: Partial<Check> = {}): Check => ({
  name,
  ok: status === 'ok',
  status,
  hint: '',
  ...extra,
});

const project = (name: string): ProjectRow =>
  ({ name, label: name, path: `/src/${name}`, exists: true }) as ProjectRow;

/** The open part's Continue: a folded part keeps its own, hidden. */
const goOn = (byTestId: (id: string) => HTMLElement[]) =>
  byTestId('onboarding-continue').find((each) => !each.closest('[hidden]'));

/**
 * No profile until `mesa init`; then onboarding at `step`, tmux missing until installed, hooks
 * missing until installed, and two folders found by discovery.
 */
async function setup(
  options: { profile?: boolean; step?: number; obsidian?: boolean; projects?: ProjectRow[] } = {},
) {
  const state = {
    profile: options.profile ?? false,
    step: options.step ?? 0,
    status: 'active',
    tmux: false,
    obsidian: options.obsidian ?? true,
    hooks: false,
    projects: options.projects ?? [],
  };
  const fake = fakeBridge();
  const healthy = (await fake.bridge(['--json', 'config'])) as { data: Config };
  const hooks = (await fake.bridge(['--json', 'hooks', 'status'])) as { data: HooksStatus };
  const missing = failure('config.yaml not found; run mesa init --vault <path>');
  const { bridge, calls } = fakeBridge({
    config: () =>
      state.profile
        ? envelope({
            ...healthy.data,
            onboarding: { status: state.status, step: state.step, discovery: 'pending' },
          })
        : missing,
    projects: () => (state.profile ? envelope(state.projects) : missing),
    // A first launch has no profile yet, so the account menu lists none.
    'profile list': () => envelope(state.profile ? [profileRow('default', { current: true })] : []),
    'obsidian vaults': () =>
      envelope({
        vaults: [{ path: '/h/Notes', name: 'Notes' }],
        suggested: '/h/Documents/Mesa',
      }),
    init: () => {
      state.profile = true;
      return envelope({
        profile: 'default',
        dir: '/h/.mesa/default',
        created: true,
        receipt: null,
      });
    },
    doctor: () =>
      envelope(
        report(
          [
            state.tmux
              ? check('tmux', 'ok', { version: '3.5a' })
              : check('tmux', 'fail', { hint: 'not found', install: 'brew install tmux' }),
            check('claude', 'ok', { version: '2.1.0' }),
            check('codex', 'warn', { install: 'brew install --cask codex' }),
            check('agy', 'warn'),
            state.obsidian
              ? check('obsidian', 'ok')
              : check('obsidian', 'warn', { install: 'brew install --cask obsidian' }),
          ],
          state.tmux ? { healthy: true, summary: 'ready' } : { healthy: false, summary: 'no tmux' },
        ),
      ),
    'doctor install': (args) => {
      const name = args.at(-1) ?? '';
      if (name === 'tmux') state.tmux = true;
      if (name === 'obsidian') state.obsidian = true;
      return envelope({ name, installed: true });
    },
    'hooks status': () =>
      envelope({ ...hooks.data, installed: state.hooks, codex: { ...hooks.data.codex } }),
    'hooks install': () => {
      state.hooks = true;
      return envelope({ ...hooks.data, changed: true, receipt: null });
    },
    discover: () =>
      envelope({
        projects: [
          { path: '/src/tide', name: 'tide', registered: false, conversations: 2, live: 0 },
          { path: '/src/cove', name: 'cove', registered: false, conversations: 9, live: 0 },
        ],
        live: [],
        conversations: [],
        total: 11,
        unplaced: 0,
      }),
    'discover adopt': (args) => {
      const path = args.at(-1) ?? '';
      state.projects.push(project(path.split('/').at(-1) ?? ''));
      return envelope({
        project: 'x',
        path,
        registered: true,
        adopted: [{ id: 'aaaaaaaa' }, { id: 'bbbbbbbb' }],
        reopened: [],
        failed: [],
        receipt: null,
      });
    },
    register: (args) => {
      state.projects.push(project(args.at(-1)?.split('/').at(-1) ?? ''));
      return envelope({ name: 'x', path: args.at(-1), created: false, receipt: null });
    },
    open: () => envelope({ id: 'sess-1', receipt: null }),
    'config set': (args) => {
      const [path, value] = [args.at(-2), JSON.parse(args.at(-1) ?? '')];
      if (path === 'onboarding.step') state.step = value;
      if (path === 'onboarding.status') state.status = value;
      return envelope({ path, value });
    },
  });
  const platform = fakePlatform({ folder: '/src/picked' });
  const byTestId = await renderWithMesa(<App />, bridge, platform);
  return { byTestId, calls, state };
}

const disabled = (element: HTMLElement | undefined) => element?.hasAttribute('disabled');
const stepTitle = (byTestId: (id: string) => HTMLElement[]) =>
  byTestId('step-section')
    .map((part) => part.querySelector('button[aria-expanded="true"]')?.textContent)
    .find(Boolean);
const sets = (calls: string[][]) =>
  calls.filter((args) => args[1] === 'config' && args[2] === 'set').map((args) => args.slice(4));

test('Vault: Obsidian vaults first, a new one suggested; one Continue creates the profile', async () => {
  const { byTestId, calls } = await setup();
  expect(byTestId('onboarding')).toHaveLength(1);
  expect(stepTitle(byTestId)).toBe('1Where notes live');
  expect(document.body.textContent).not.toContain('profile');
  expect(byTestId('vault-choice').map((row) => row.textContent)).toEqual([
    'Notes/h/Notes',
    'Create a new vault/h/Documents/Mesa',
  ]);
  expect(byTestId('vault-choice').map((row) => row.querySelector('code')?.title)).toEqual([
    '/h/Notes',
    '/h/Documents/Mesa',
  ]);
  expect(
    byTestId('vault-choice')[0]?.querySelector('[role="radio"]')?.getAttribute('data-state'),
  ).toBe('checked');
  await click(
    byTestId('vault-choice')[1]?.querySelector<HTMLElement>('[role="radio"]') ?? undefined,
  );
  await click(goOn(byTestId));
  expect(calls).toContainEqual(['--json', 'init', '--vault=/h/Documents/Mesa']);
  expect(stepTitle(byTestId)).toBe('2What sessions need');
});

test('Vault: without Obsidian, Create a new vault is preselected and Install obsidian installs it', async () => {
  const { byTestId, calls } = await setup({ obsidian: false });
  const states = byTestId('vault-choice').map((row) =>
    row.querySelector('[role="radio"]')?.getAttribute('data-state'),
  );
  expect(states).toEqual(['unchecked', 'checked']);
  const notice = byTestId('obsidian-missing')[0];
  expect(notice?.textContent).toContain('Obsidian is not installed');
  await click(notice?.querySelector<HTMLElement>('[data-testid="install-button"]') ?? undefined);
  expect(calls).toContainEqual(['--json', 'doctor', 'install', 'obsidian']);
  expect(byTestId('obsidian-missing')).toHaveLength(0);
  // The new vault stays chosen: the old list is no better for a fresh Obsidian.
  expect(
    byTestId('vault-choice').map((row) =>
      row.querySelector('[role="radio"]')?.getAttribute('data-state'),
    ),
  ).toEqual(['unchecked', 'checked']);
});

test('Projects: Continue needs a ticked folder with no project yet; with one, nothing starts ticked', async () => {
  const first = await setup({ profile: true, step: 1 });
  await click(first.byTestId('discovery-tick')[0]);
  await click(first.byTestId('discovery-tick')[1]);
  expect(disabled(goOn(first.byTestId))).toBe(true);
  document.body.innerHTML = '';
  const again = await setup({ profile: true, step: 1, projects: [project('harbor')] });
  expect(again.byTestId('discovery-tick').map((tick) => tick.getAttribute('data-state'))).toEqual([
    'unchecked',
    'unchecked',
  ]);
  expect(disabled(goOn(again.byTestId))).toBe(false);
});

test('Requirements: Continue waits for tmux and the hooks; Install fixes tmux, Install hooks the hooks', async () => {
  const { byTestId, calls } = await setup({ profile: true, step: 0 });
  expect(stepTitle(byTestId)).toBe('2What sessions need');
  expect(disabled(goOn(byTestId))).toBe(true);
  expect(byTestId('onboarding-skip-hooks')).toEqual([]);
  await click(byTestId('install-button')[0]);
  expect(calls).toContainEqual(['--json', 'doctor', 'install', 'tmux']);
  expect(disabled(goOn(byTestId))).toBe(true);
  expect(byTestId('onboarding-skip-hooks')).toHaveLength(1);
  expect(byTestId('onboarding')[0]?.textContent).toContain(
    "Adds status hooks to your agents' settings",
  );
  await click(byTestId('onboarding-install-hooks')[0]);
  expect(calls).toContainEqual(['--json', 'hooks', 'install']);
  expect(byTestId('onboarding')[0]?.textContent).toContain('Session hooks, done');
  await click(goOn(byTestId));
  expect(sets(calls)).toEqual([['onboarding.step', '1']]);
  expect(stepTitle(byTestId)).toBe('3Your projects and conversations');
});

test('Requirements: Skip moves on without the hooks', async () => {
  const { byTestId, calls, state } = await setup({ profile: true, step: 0 });
  state.tmux = true;
  await click(byTestId('onboarding-recheck')[0]);
  await click(byTestId('onboarding-skip-hooks')[0]);
  expect(calls).not.toContainEqual(['--json', 'hooks', 'install']);
  expect(stepTitle(byTestId)).toBe('3Your projects and conversations');
});

test('Projects: folders by conversations, ticked, come in with their conversations and a count of them', async () => {
  const { byTestId, calls } = await setup({ profile: true, step: 1 });
  expect(stepTitle(byTestId)).toBe('3Your projects and conversations');
  expect(byTestId('discovered-project').map((row) => row.textContent)).toEqual([
    'cove/src/cove9 conversations',
    'tide/src/tide2 conversations',
  ]);
  await click(byTestId('discovery-tick')[1]);
  await click(
    [...(byTestId('onboarding')[0]?.querySelectorAll('button') ?? [])].find((b) =>
      b.textContent?.includes('Add another folder'),
    ),
  );
  await click(document.getElementById('onboarding-past') ?? undefined);
  const add = goOn(byTestId);
  expect(add?.textContent).toBe('Add 2 projects and 9 conversations');
  await click(add);
  const paths = (verb: string) =>
    calls.filter((args) => args.includes(verb)).map((args) => args.at(-1));
  expect(paths('register')).toEqual(['/src/picked']);
  expect(paths('adopt')).toEqual(['/src/cove']);
  // It stays on what it did until Continue.
  expect(byTestId('discovery-summary')[0]?.textContent).toContain('2 conversations added');
  // Looking at another part does not lose it.
  const header = (at: number) => byTestId('step-section')[at]?.querySelector('button') ?? undefined;
  await click(header(1));
  expect(byTestId('discovery-summary')[0]?.closest('[hidden]')).toBeTruthy();
  await click(header(2));
  expect(byTestId('discovery-summary')[0]?.closest('[hidden]')).toBeNull();
  await click(goOn(byTestId));
  expect(sets(calls)).toEqual([
    ['onboarding.discovery', '"started"'],
    ['onboarding.discovery', '"complete"'],
    ['onboarding.step', '2'],
  ]);
  expect(stepTitle(byTestId)).toBe('4First session');
  expect(byTestId('discovery-dialog')).toEqual([]);
});

test('Projects: without past conversations, only the folders are registered; a done part opens again', async () => {
  const { byTestId, calls } = await setup({ profile: true, step: 1 });
  const all = () => byTestId('onboarding-select-all')[0];
  await click(all());
  expect(byTestId('onboarding')[0]?.textContent).toContain('0 of 2 selected');
  await click(all());
  await click(goOn(byTestId));
  expect(calls.filter((args) => args.includes('adopt'))).toEqual([]);
  expect(calls.filter((args) => args[1] === 'register')).toHaveLength(2);
  expect(stepTitle(byTestId)).toBe('4First session');
  const header = (at: number) => byTestId('step-section')[at]?.querySelector('button') ?? undefined;
  expect(header(0)?.disabled).toBe(true);
  await click(header(1));
  expect(stepTitle(byTestId)).toBe('What sessions need, done');
  await click(header(3));
  expect(stepTitle(byTestId)).toBe('4First session');
});

test('First session: Start session opens it with Claude and completes onboarding', async () => {
  const { byTestId, calls } = await setup({ profile: true, step: 2, projects: [project('cove')] });
  expect(stepTitle(byTestId)).toBe('4First session');
  await click(byTestId('onboarding-start')[0]);
  expect(calls).toContainEqual([
    '--json',
    'open',
    '--no-parent',
    '--agent',
    'claude',
    '--',
    'cove',
  ]);
  expect(sets(calls)).toEqual([['onboarding.status', '"complete"']]);
  expect(byTestId('onboarding')).toEqual([]);
});

test('First session: Not now completes onboarding without a session', async () => {
  const { byTestId, calls } = await setup({ profile: true, step: 2, projects: [project('cove')] });
  await click(byTestId('onboarding-later')[0]);
  expect(calls.filter((args) => args[1] === 'open')).toEqual([]);
  expect(sets(calls)).toEqual([['onboarding.status', '"complete"']]);
  expect(byTestId('onboarding')).toEqual([]);
});

test('relaunching mid-flow resumes at the saved step', async () => {
  const { byTestId } = await setup({ profile: true, step: 1 });
  expect(stepTitle(byTestId)).toBe('3Your projects and conversations');
});
