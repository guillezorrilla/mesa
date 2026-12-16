import { expect, test } from 'vitest';
import { aboutCommands } from './about';
import { automationsCommands } from './automations';
import { decisionsCommands } from './decisions';
import { doctorCommands } from './doctor';
import { filesCommands } from './files';
import { gitCommands } from './git';
import { impactCommands } from './impact';
import { importsCommands } from './imports';
import { instructionsCommands } from './instructions';
import { notificationsCommands } from './notifications';
import { projectsCommands } from './projects';
import { prsCommands } from './prs';
import { reviewCommands } from './review';
import { sessionsCommands } from './sessions';
import { settingsCommands } from './settings';
import { skillsCommands } from './skills';
import { slashCommandsCommands } from './slash';
import { sourcesCommands } from './sources';
import { usageCommands } from './usage';
import { vaultCommands } from './vault';
import { worktreesCommands } from './worktrees';

// COMMANDS spreads the domain tables, so a name in two of them would silently keep the last.
test('no command name is defined by two domain tables', () => {
  const names = [
    aboutCommands,
    automationsCommands,
    decisionsCommands,
    doctorCommands,
    filesCommands,
    gitCommands,
    impactCommands,
    importsCommands,
    notificationsCommands,
    projectsCommands,
    prsCommands,
    reviewCommands,
    instructionsCommands,
    sessionsCommands,
    settingsCommands,
    skillsCommands,
    slashCommandsCommands,
    sourcesCommands,
    usageCommands,
    vaultCommands,
    worktreesCommands,
  ].flatMap(Object.keys);
  expect(names.filter((name, at) => names.indexOf(name) !== at)).toEqual([]);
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
