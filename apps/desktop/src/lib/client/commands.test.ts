import { expect, test } from 'vitest';
import { automationsCommands } from './bots/automations';
import { aboutCommands } from './mesa/about';
import { doctorCommands } from './mesa/doctor';
import { machineMovesCommands } from './mesa/machineMoves';
import { machinesCommands } from './mesa/machines';
import { apiCommands } from './profile/api';
import { decisionsCommands } from './profile/decisions';
import { impactCommands } from './profile/impact';
import { notificationsCommands } from './profile/notifications';
import { settingsCommands } from './profile/settings';
import { usageCommands } from './profile/usage';
import { vaultCommands } from './profile/vault';
import { filesCommands } from './projects/files';
import { gitCommands } from './projects/git';
import { instructionsCommands } from './projects/instructions';
import { projectsCommands } from './projects/projects';
import { prsCommands } from './projects/prs';
import { skillsCommands } from './projects/skills';
import { worktreesCommands } from './projects/worktrees';
import { requestLinkCommands } from './sessions/requestLink';
import { reviewCommands } from './sessions/review';
import { sessionsCommands } from './sessions/sessions';
import { slashCommandsCommands } from './sessions/slash';
import { terminalCommands } from './sessions/terminal';
import { importsCommands } from './sources/imports';
import { sourcesCommands } from './sources/sources';

// COMMANDS spreads the domain tables, so a name in two of them would silently keep the last.
test('no command name is defined by two domain tables', () => {
  const names = [
    aboutCommands,
    apiCommands,
    automationsCommands,
    decisionsCommands,
    doctorCommands,
    filesCommands,
    gitCommands,
    impactCommands,
    importsCommands,
    machineMovesCommands,
    machinesCommands,
    notificationsCommands,
    projectsCommands,
    prsCommands,
    reviewCommands,
    instructionsCommands,
    requestLinkCommands,
    sessionsCommands,
    settingsCommands,
    skillsCommands,
    slashCommandsCommands,
    sourcesCommands,
    terminalCommands,
    usageCommands,
    vaultCommands,
    worktreesCommands,
  ].flatMap(Object.keys);
  expect(names.filter((name, at) => names.indexOf(name) !== at)).toEqual([]);
});

test('API migration and response checks use separate commands and keep input on stdin', () => {
  const plan = apiCommands['api.plan'];
  const check = apiCommands['api.check'];
  const inventory = { collections: [], environments: [] };
  const migration = {
    workspace: inventory,
    incoming: inventory,
    choices: { ships: 'copy' as const },
  };
  const response = { status: 422, elapsedMs: 2, headers: [], body: 'private', bytes: 7 };
  const capture = { checks: [], response };
  expect(plan.argv(migration)).toEqual(['api', 'plan']);
  expect(plan.stdin?.(migration)).toBe(JSON.stringify(migration));
  expect(check.argv(capture)).toEqual(['api', 'check']);
  expect(check.stdin?.(capture)).toBe(JSON.stringify(capture));
});

test('decisions.keys.set puts the key on stdin and never in argv', () => {
  const set = decisionsCommands['decisions.keys.set'];
  const args = { provider: 'cloudflare' as const, key: 'cf-test-key', account: 'acct-0001' };
  expect(set.argv(args)).toEqual([
    'decisions',
    'key',
    'set',
    '--account',
    'acct-0001',
    '--',
    'cloudflare',
  ]);
  expect(set.stdin?.(args)).toBe('cf-test-key');
});

test('sessions.open names the advisor and what it checks', () => {
  const open = sessionsCommands['sessions.open'].argv;
  expect(open({ project: 'lantern-cove', advisor: 'sage', advisorChecks: 'plan' })).toEqual([
    'open',
    '--no-parent',
    '--advisor=sage',
    '--advisor-checks=plan',
    '--',
    'lantern-cove',
  ]);
});

test("sessions.open names each additional project with --with=, before the session's branch", () => {
  const open = sessionsCommands['sessions.open'].argv;
  expect(open({ project: 'lantern-cove', with: ['tide-pool', 'harbor'], worktree: true })).toEqual([
    'open',
    '--no-parent',
    '--with=tide-pool',
    '--with=harbor',
    '--worktree',
    '--',
    'lantern-cove',
  ]);
  expect(open({ project: 'lantern-cove', with: ['tide-pool'], branch: 'shared' })).toEqual([
    'open',
    '--no-parent',
    '--with=tide-pool',
    '--branch=shared',
    '--',
    'lantern-cove',
  ]);
});

// Inside a session's window the CLI prints a compact agent view; the app always reads every field.
test('the app reads every field of the sessions it lists and shows, wherever it runs', () => {
  const id = { id: 'aaaaaaaa' };
  expect([
    sessionsCommands['sessions.list'].argv(undefined),
    sessionsCommands['sessions.all'].argv(undefined),
    sessionsCommands['sessions.archived'].argv(undefined),
    sessionsCommands['sessions.crew'].argv(id),
    sessionsCommands['sessions.show'].argv(id),
  ]).toEqual([
    ['sessions', '--tree', '--bots', '--full'],
    ['sessions', '--all', '--tree', '--full'],
    ['sessions', '--archived', '--full'],
    ['sessions', '--children', '--full', '--', 'aaaaaaaa'],
    ['show', '--full', '--', 'aaaaaaaa'],
  ]);
});
