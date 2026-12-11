import { readFileSync, statSync } from 'node:fs';
import { expect, test } from 'vitest';
import { DEFAULT_COMMIT_RECIPE, DEFAULT_PULL_REQUEST_RECIPE } from '../git/recipes.js';
import { lockDeps, tempDir, thrown } from '../testing/index.js';
import { loadConfig, setConfigValue } from './config.js';
import { profilePaths, resolveProfileName } from './paths.js';
import { DEFAULT_APPEARANCE, DEFAULT_TERMINAL_PREFERENCES } from './preferences.js';
import { initProfile, openProfile } from './profile.js';
import { DEFAULT_SHORTCUTS } from './shortcuts.js';

test('the flag wins over MESA_PROFILE, which wins over default', () => {
  expect(resolveProfileName('personal', { MESA_PROFILE: 'work' })).toBe('personal');
  expect(resolveProfileName(undefined, { MESA_PROFILE: 'work' })).toBe('work');
  expect(resolveProfileName(undefined, {})).toBe('default');
});

test('profile paths live under <home>/.mesa/<profile>', () => {
  expect(profilePaths('/h', 'work')).toEqual({
    root: '/h/.mesa/work',
    config: '/h/.mesa/work/config.yaml',
    registry: '/h/.mesa/work/registry.yaml',
    sessions: '/h/.mesa/work/sessions',
    events: '/h/.mesa/work/sessions/events',
    listing: '/h/.mesa/work/sessions/listing.json',
    lineCounts: '/h/.mesa/work/sessions/line-counts.json',
    fetches: '/h/.mesa/work/sessions/fetches.json',
    logs: '/h/.mesa/work/sessions/logs',
    journals: '/h/.mesa/work/sessions/journals',
    hosts: '/h/.mesa/work/hosts',
    commandSocket: '/h/.mesa/work/run/serve.sock',
    runs: '/h/.mesa/work/sessions/runs',
    generalRuns: '/h/.mesa/work/sessions/general-runs',
    serverLogs: '/h/.mesa/work/logs',
    checks: '/h/.mesa/work/checks',
    cloudAsks: '/h/.mesa/work/cloud-asks.json',
    cloudDeploys: '/h/.mesa/work/cloud-deploys.json',
    costs: '/h/.mesa/work/sessions/costs',
    decisions: '/h/.mesa/work/sessions/decisions',
    decisionLog: '/h/.mesa/work/decision-log',
    usage: '/h/.mesa/work/usage.json',
    notifications: '/h/.mesa/work/notifications.json',
    prs: '/h/.mesa/work/prs',
    prVoice: '/h/.mesa/work/prs/voice.md',
    prEvents: '/h/.mesa/work/pr-events.json',
    prBranches: '/h/.mesa/work/pr-branches.json',
    reviewNotes: '/h/.mesa/work/review-notes',
    reports: '/h/.mesa/work/reports.json',
    tasks: '/h/.mesa/work/tasks.json',
    placements: '/h/.mesa/work/placements.json',
    prompts: '/h/.mesa/work/prompts.json',
    automations: '/h/.mesa/work/automations.yaml',
    automationState: '/h/.mesa/work/automation-state.yaml',
    tickets: '/h/.mesa/work/tickets.yaml',
    pendingImportNotes: '/h/.mesa/work/pending-import-notes.yaml',
    importProgress: '/h/.mesa/work/import-progress',
    backups: '/h/.mesa/work/backups',
    attachScripts: '/h/.mesa/work/attach',
    bin: '/h/.mesa/work/bin',
    worktrees: '/h/.mesa/work/worktrees',
    worktreeSizes: '/h/.mesa/work/worktree-sizes.json',
    checkouts: '/h/.mesa/work/checkouts',
    handoffs: '/h/.mesa/work/handoffs',
    tmuxSocket: 'mesa-work',
  });
});

test('init creates a 0700 dir, sessions/, and a 0600 config with defaults', () => {
  const paths = profilePaths(tempDir(), 'default');
  expect(initProfile(paths, { vault: '/tmp/v' })).toEqual({ created: true, path: paths.config });
  expect(statSync(paths.root).mode & 0o777).toBe(0o700);
  expect(statSync(paths.sessions).isDirectory()).toBe(true);
  expect(statSync(paths.config).mode & 0o777).toBe(0o600);
  expect(readFileSync(paths.config, 'utf8')).toMatch(/^# Mesa profile config/);
  expect(loadConfig(paths.config)).toEqual({
    vault: '/tmp/v',
    vaultCapture: true,
    defaultAgent: 'claude',
    skills: ['mesa', 'mesa-handoff', 'mesa-vault'],
    decisions: { model: 'none', threshold: 0.7, experimental: true },
    sessions: {
      log: true,
      statusLineCost: false,
      prEvents: false,
      childReports: true,
      reportHoldSeconds: 120,
      sleepAfterMinutes: 0,
      guidelines: true,
      keepAwake: 'off',
    },
    usage: { dailyAlertUsd: 0, weeklyAlertUsd: 0, monthlyAlertUsd: 0, prices: {} },
    notifications: {
      quiet: false,
      visualAlert: true,
      inputRequired: 'sound',
      finished: 'sound',
      subagent: 'silent',
      doctor: 'silent',
      automation: 'silent',
    },
    phone: { push: 'away', awayAfter: 5, finished: true },
    application: { warnBeforeQuit: true, backupOnClose: false },
    onboarding: {
      status: 'active',
      step: 0,
      discovery: 'pending',
      decisionTip: 'pending',
      phoneBeta: 'pending',
    },
    appearance: DEFAULT_APPEARANCE,
    terminal: { app: 'Terminal', ...DEFAULT_TERMINAL_PREFERENCES },
    editor: { fontSize: 13, tabSize: 2, wordWrap: false, vim: false, external: [] },
    worktrees: {
      location: 'profile',
      fetch: false,
      sparseDirectories: [],
      carry: [],
      setup: [],
      setupWhile: 'block',
      teardown: [],
      deleteBranch: false,
    },
    shortcuts: DEFAULT_SHORTCUTS,
    sidebar: { tabStyle: 'compact' },
    projects: { sort: 'name' },
    grid: { groups: [] },
    run: { permissionMode: 'acceptEdits', allowedTools: [] },
    agents: { claude: {}, codex: {}, antigravity: {} },
    git: {
      commitMessageRecipe: DEFAULT_COMMIT_RECIPE,
      pullRequestRecipe: DEFAULT_PULL_REQUEST_RECIPE,
    },
    update: {},
    keys: {},
    logs: {
      panel: true,
      cloudTab: true,
      views: [],
      prodAsk: [],
      mask: true,
      fixProjects: {},
      askModel: 'claude-opus-5-5',
      recentProjects: [],
      starredProjects: [],
    },
  });
});

test('init is idempotent, profiles are independent, and invalid input leaves nothing', () => {
  const home = tempDir();
  const main = profilePaths(home, 'default');
  initProfile(main, { vault: '/tmp/v' });
  const before = readFileSync(main.config, 'utf8');
  expect(initProfile(main, { vault: '/tmp/other', agent: 'codex' }).created).toBe(false);
  expect(readFileSync(main.config, 'utf8')).toBe(before);

  const work = profilePaths(home, 'work');
  initProfile(work, { vault: '/tmp/w', agent: 'codex' });
  expect(openProfile(work).config).toMatchObject({
    vault: '/tmp/w',
    defaultAgent: 'codex',
  });

  const bad = profilePaths(home, 'bad');
  expect(thrown(() => initProfile(bad, { vault: 'relative' })).code).toBe('invalid_config');
  expect(() => statSync(bad.root)).toThrow();
});

test('opening an uninitialised profile is not_found with the init hint', () => {
  const { code, message } = thrown(() => openProfile(profilePaths(tempDir(), 'none')));
  expect(code).toBe('not_found');
  expect(message).toContain('run mesa init');
});

test('onboarding.discovery defaults to pending, takes its four states, and refuses any other', () => {
  const paths = profilePaths(tempDir(), 'default');
  initProfile(paths, { vault: '/tmp/v' });
  expect(loadConfig(paths.config).onboarding.discovery).toBe('pending');
  for (const state of ['started', 'complete', 'dismissed', 'pending']) {
    expect(setConfigValue(paths.config, 'onboarding.discovery', state, lockDeps()).value).toBe(
      state,
    );
  }
  expect(
    thrown(() => setConfigValue(paths.config, 'onboarding.discovery', 'done', lockDeps())).code,
  ).toBe('invalid_config');
  expect(loadConfig(paths.config).onboarding.discovery).toBe('pending');
});

test('onboarding.decisionTip defaults to pending and takes dismissed, once the tip is closed', () => {
  const paths = profilePaths(tempDir(), 'default');
  initProfile(paths, { vault: '/tmp/v' });
  expect(loadConfig(paths.config).onboarding.decisionTip).toBe('pending');
  expect(
    setConfigValue(paths.config, 'onboarding.decisionTip', 'dismissed', lockDeps()).value,
  ).toBe('dismissed');
  expect(
    thrown(() => setConfigValue(paths.config, 'onboarding.decisionTip', 'hidden', lockDeps())).code,
  ).toBe('invalid_config');
  expect(loadConfig(paths.config).onboarding.decisionTip).toBe('dismissed');
});

test('onboarding.phoneBeta defaults to pending and takes dismissed, once the dialog is closed', () => {
  const paths = profilePaths(tempDir(), 'default');
  initProfile(paths, { vault: '/tmp/v' });
  expect(loadConfig(paths.config).onboarding.phoneBeta).toBe('pending');
  expect(setConfigValue(paths.config, 'onboarding.phoneBeta', 'dismissed', lockDeps()).value).toBe(
    'dismissed',
  );
  expect(
    thrown(() => setConfigValue(paths.config, 'onboarding.phoneBeta', 'hidden', lockDeps())).code,
  ).toBe('invalid_config');
  expect(loadConfig(paths.config).onboarding.phoneBeta).toBe('dismissed');
});
