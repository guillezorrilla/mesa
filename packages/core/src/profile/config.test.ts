import { spawn } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, expect, test } from 'vitest';
import { lockDeps, tempDir, thrown } from '../testing/index.js';
import {
  buildBackupSettings,
  loadConfig,
  readConfig,
  redactConfig,
  resolveKey,
  setConfigValue,
} from './config.js';
import { profilePaths } from './paths.js';
import { initProfile } from './profile.js';

let file: string;
beforeEach(() => {
  const paths = profilePaths(tempDir(), 'default');
  initProfile(paths, { vault: '/tmp/v' });
  file = paths.config;
});

const PAUSE = new Int32Array(new SharedArrayBuffer(4));
const pause = (ms: number) => Atomics.wait(PAUSE, 0, 0, ms);

test('two interleaved config sets both survive: the second waits for the first lock', async () => {
  // The second set runs in its own process on core's build (pnpm verify builds before testing).
  const built = new URL('../../dist/profile/config.js', import.meta.url).href;
  const ready = join(tempDir(), 'second-is-setting');
  const script = [
    `import { writeFileSync } from 'node:fs';`,
    `import { setConfigValue } from ${JSON.stringify(built)};`,
    `const [file, ready] = process.argv.slice(1);`,
    `writeFileSync(ready, '');`,
    `setConfigValue(file, 'keys.beta', 'two', { processId: process.pid, processAlive: () => true, clock: () => new Date() });`,
  ].join('\n');
  let second: Promise<number | null> | undefined;
  setConfigValue(file, 'keys.alpha', 'one', lockDeps(), () => {
    // The first has read the file and holds its lock; the second starts and reads it now.
    const child = spawn(process.execPath, ['--input-type=module', '-e', script, file, ready], {
      stdio: 'inherit',
    });
    second = new Promise((done) => child.on('exit', done));
    for (let waited = 0; !existsSync(ready) && waited < 10_000; waited += 10) pause(10);
    pause(300);
  });
  expect(await second).toBe(0);
  expect(loadConfig(file).keys).toEqual({ alpha: 'one', beta: 'two' });
});

test('set rewrites one field, keeps the others and every comment, and redacts keys', () => {
  writeFileSync(file, `${readFileSync(file, 'utf8')}# my note\n`);
  expect(setConfigValue(file, 'defaultAgent', 'codex', lockDeps())).toEqual({
    value: 'codex',
    changed: true,
  });
  expect(setConfigValue(file, 'decisions.threshold', '0.5', lockDeps()).value).toBe(0.5);
  expect(setConfigValue(file, 'keys.jev', 'sk-secret', lockDeps()).value).toBe('***');
  // The same value again, or a default written out, changes nothing.
  expect(setConfigValue(file, 'keys.jev', 'sk-secret', lockDeps()).changed).toBe(false);
  expect(setConfigValue(file, 'terminal.app', 'Terminal', lockDeps()).changed).toBe(false);

  const text = readFileSync(file, 'utf8');
  expect(text).toContain('# my note');
  expect(text).toContain('Mesa profile config');
  expect(text).toContain('keys:\n  jev: sk-secret\n');
  expect(loadConfig(file)).toMatchObject({
    vault: '/tmp/v',
    defaultAgent: 'codex',
    decisions: { model: 'none', threshold: 0.5 },
  });
  expect(redactConfig(loadConfig(file)).keys).toEqual({ jev: '***' });
});

test('an invalid value or file is invalid_config with the failing field, and the file is kept', () => {
  const before = readFileSync(file, 'utf8');
  expect(thrown(() => setConfigValue(file, 'decisions.threshold', '2', lockDeps())).code).toBe(
    'invalid_config',
  );
  expect(thrown(() => setConfigValue(file, 'defaultAgnet', 'codex', lockDeps())).code).toBe(
    'invalid_config',
  );
  expect(readFileSync(file, 'utf8')).toBe(before);

  writeFileSync(file, 'vault: relative/path\ndecisions:\n  threshold: 3\n');
  expect(thrown(() => loadConfig(file))).toEqual({
    code: 'invalid_config',
    message: `${file}: vault: must be an absolute path`,
  });

  // A model Mesa does not ask is an error with the field and the models it takes.
  writeFileSync(file, 'vault: /tmp/v\ndecisions:\n  model: haiku\n');
  expect(thrown(() => loadConfig(file))).toEqual({
    code: 'invalid_config',
    message: `${file}: decisions.model: Invalid option: expected one of "jev"|"clef"|"none"`,
  });
});

test('a config that still names a backend or the removed adapter loads, with the rules alone', () => {
  writeFileSync(file, 'vault: /tmp/v\ndecisions:\n  backend: adapter\n  adapter: codex\n');
  expect(loadConfig(file).decisions).toEqual({ model: 'none', threshold: 0.7, experimental: true });
  writeFileSync(file, 'vault: /tmp/v\ndecisions:\n  backend: rules\n  threshold: 0.5\n');
  expect(loadConfig(file).decisions).toEqual({ model: 'none', threshold: 0.5, experimental: true });
  writeFileSync(file, 'vault: /tmp/v\ndecisions:\n  adapter: claude\n  model: clef\n');
  expect(loadConfig(file).decisions).toEqual({ model: 'clef', threshold: 0.7, experimental: true });
  // Any other unknown field is dropped and named, as one a newer Mesa wrote (#1079).
  writeFileSync(file, 'vault: /tmp/v\ndecisions:\n  temperature: 0\n');
  expect(readConfig(file)).toMatchObject({
    config: { decisions: { model: 'none', threshold: 0.7 } },
    unknownKeys: ['decisions.temperature'],
  });
});

test('a config a newer Mesa wrote loads without the keys this one does not know, naming each', () => {
  writeFileSync(
    file,
    [
      'vault: /tmp/v',
      'futureSection:',
      '  on: true',
      'sessions:',
      '  futureFlag: true',
      '  keepAwake: working',
      'worktrees:',
      '  futureMode: fast',
      '  carry: [.env]',
      'decisions:',
      '  futureModel: x',
      '  threshold: 0.5',
      '',
    ].join('\n'),
  );
  const before = readFileSync(file, 'utf8');
  const { config, unknownKeys } = readConfig(file);
  expect([...unknownKeys].sort()).toEqual([
    'decisions.futureModel',
    'futureSection',
    'sessions.futureFlag',
    'worktrees.futureMode',
  ]);
  expect(config).not.toHaveProperty('futureSection');
  expect(config.sessions.keepAwake).toBe('working');
  expect(config.worktrees.carry).toEqual(['.env']);
  expect(config.decisions.threshold).toBe(0.5);
  expect(loadConfig(file)).toEqual(config);
  // Loading changes nothing in the file; a known key with a bad value still fails.
  expect(readFileSync(file, 'utf8')).toBe(before);
  writeFileSync(file, `${before}update:\n  channel: nightly\n`);
  expect(thrown(() => loadConfig(file)).code).toBe('invalid_config');
});

test('config set still refuses a key Mesa does not know, naming it and writing nothing', () => {
  const before = readFileSync(file, 'utf8');
  expect(thrown(() => setConfigValue(file, 'sessions.futureFlag', 'true', lockDeps()))).toEqual({
    code: 'invalid_config',
    message: expect.stringContaining('sessions.futureFlag'),
  });
  expect(readFileSync(file, 'utf8')).toBe(before);
  expect(readConfig(file).unknownKeys).toEqual([]);
});

test('a config that still holds the removed board settings loads, and ignores them', () => {
  writeFileSync(
    file,
    'vault: /tmp/v\nboard:\n  view: cards\n  sort: manual\n  order: [aaaaaaaa]\n',
  );
  const config = loadConfig(file);
  expect(config.vault).toBe('/tmp/v');
  expect(config).not.toHaveProperty('board');
  expect(setConfigValue(file, 'projects.sort', 'recent', lockDeps()).value).toBe('recent');
  const before = readFileSync(file, 'utf8');
  expect(thrown(() => setConfigValue(file, 'board.view', 'list', lockDeps())).code).toBe(
    'invalid_config',
  );
  expect(readFileSync(file, 'utf8')).toBe(before);
  // A backup taken before the removal restores too.
  expect(buildBackupSettings({ board: { view: 'cards' } }, file)).not.toHaveProperty('board');
});

test('usage alert thresholds default off and reject negative budgets', () => {
  expect(loadConfig(file).usage).toEqual({
    dailyAlertUsd: 0,
    weeklyAlertUsd: 0,
    monthlyAlertUsd: 0,
    prices: {},
  });
  expect(setConfigValue(file, 'usage.dailyAlertUsd', '2.5', lockDeps()).value).toBe(2.5);
  const before = readFileSync(file, 'utf8');
  expect(thrown(() => setConfigValue(file, 'usage.weeklyAlertUsd', '-1', lockDeps())).code).toBe(
    'invalid_config',
  );
  expect(readFileSync(file, 'utf8')).toBe(before);
});

test('editor preferences and external argv validate before saving', () => {
  expect(setConfigValue(file, 'editor.vim', 'true', lockDeps()).value).toBe(true);
  expect(setConfigValue(file, 'editor.tabSize', '4', lockDeps()).value).toBe(4);
  expect(
    setConfigValue(
      file,
      'editor.external',
      '["/usr/bin/open", "-a", "TextEdit", "{file}"]',
      lockDeps(),
    ).value,
  ).toEqual(['/usr/bin/open', '-a', 'TextEdit', '{file}']);
  const before = readFileSync(file, 'utf8');
  for (const value of [
    '["sh", "-c", "{file}"]',
    '["/bin/sh", "-c", "{file}{file}"]',
    '["/bin/sh", "-c"]',
  ] as const) {
    expect(thrown(() => setConfigValue(file, 'editor.external', value, lockDeps())).code).toBe(
      'invalid_config',
    );
    expect(readFileSync(file, 'utf8')).toBe(before);
  }
});

test('appearance and terminal preferences validate in the profile config', () => {
  expect(loadConfig(file)).toMatchObject({
    appearance: {
      theme: 'system',
      fontSize: 16,
      diffFontSize: 13,
      fileTreeFontSize: 14,
      colorVision: 'normal',
    },
    terminal: { app: 'Terminal', theme: 'follow', fontSize: 13, scrollSpeed: 3 },
  });
  expect(setConfigValue(file, 'appearance.theme', 'dark', lockDeps()).value).toBe('dark');
  expect(setConfigValue(file, 'appearance.colorVision', 'red-green', lockDeps()).value).toBe(
    'red-green',
  );
  expect(setConfigValue(file, 'terminal.optionAsMeta', 'true', lockDeps()).value).toBe(true);
  for (const path of ['appearance.diffFontSize', 'appearance.fileTreeFontSize'])
    for (const size of [10, 20])
      expect(setConfigValue(file, path, String(size), lockDeps()).value).toBe(size);
  const before = readFileSync(file, 'utf8');
  for (const [path, value] of [
    ['appearance.fontSize', '7'],
    ['appearance.diffFontSize', '9'],
    ['appearance.diffFontSize', '21'],
    ['appearance.diffFontSize', '13.5'],
    ['appearance.fileTreeFontSize', '9'],
    ['appearance.fileTreeFontSize', '21'],
    ['appearance.colorVision', 'unknown'],
    ['terminal.scrollSpeed', '21'],
    ['terminal.fontFamily', '""'],
  ] as const) {
    expect(thrown(() => setConfigValue(file, path, value, lockDeps())).code).toBe('invalid_config');
    expect(readFileSync(file, 'utf8')).toBe(before);
  }
});

test('worktree settings retain the profile default and reject unsafe directories', () => {
  expect(loadConfig(file).worktrees).toEqual({
    location: 'profile',
    fetch: false,
    sparseDirectories: [],
    carry: [],
    setup: [],
    setupWhile: 'block',
    teardown: [],
    deleteBranch: false,
  });
  expect(setConfigValue(file, 'worktrees.location', 'nested', lockDeps()).value).toBe('nested');
  expect(setConfigValue(file, 'worktrees.deleteBranch', 'true', lockDeps()).value).toBe(true);
  expect(loadConfig(file).worktrees.deleteBranch).toBe(true);
  expect(
    setConfigValue(file, 'worktrees.sparseDirectories', '[src, docs]', lockDeps()).value,
  ).toEqual(['src', 'docs']);
  const before = readFileSync(file, 'utf8');
  for (const [path, value] of [
    ['worktrees.location', 'custom'],
    ['worktrees.sparseDirectories', '["../outside"]'],
    ['worktrees.carry', '[".git/objects"]'],
    ['worktrees.deleteBranch', 'sometimes'],
  ] as const) {
    expect(thrown(() => setConfigValue(file, path, value, lockDeps())).code).toBe('invalid_config');
    expect(readFileSync(file, 'utf8')).toBe(before);
  }
});

test('a config written before carry took files is still read', () => {
  writeFileSync(file, 'vault: /tmp/v\nworktrees:\n  carryIgnoredDirectories: [cache, .env]\n');
  expect(loadConfig(file).worktrees.carry).toEqual(['cache', '.env']);
  // Set by the old name, it is the new one.
  setConfigValue(file, 'worktrees.carryIgnoredDirectories', '[cache]', lockDeps());
  expect(loadConfig(file).worktrees.carry).toEqual(['cache']);
});

test('a YAML syntax error reports the position, never the source text', () => {
  writeFileSync(file, 'vault: /tmp/v\nkeys:\n  jev: "sk-secret\n');
  const { code, message } = thrown(() => loadConfig(file));
  expect(code).toBe('invalid_config');
  expect(message).toMatch(/not valid YAML at line \d+/);
  expect(message).not.toContain('sk-secret');
});

test('env key references resolve from the injected environment', () => {
  setConfigValue(file, 'keys.maps', 'env:MAPS_KEY', lockDeps());
  setConfigValue(file, 'keys.plain', 'literal', lockDeps());
  const config = loadConfig(file);
  expect(resolveKey(config, 'maps', { MAPS_KEY: 'from-env' })).toBe('from-env');
  expect(resolveKey(config, 'maps', {})).toBeUndefined();
  expect(resolveKey(config, 'plain', {})).toBe('literal');
  expect(resolveKey(config, 'missing', {})).toBeUndefined();
});

test('a set repairs a value the file holds by hand that does not validate', () => {
  writeFileSync(file, readFileSync(file, 'utf8').replace('threshold: 0.7', 'threshold: 3'));
  expect(thrown(() => loadConfig(file)).code).toBe('invalid_config');
  expect(setConfigValue(file, 'decisions.threshold', '0.5', lockDeps())).toEqual({
    value: 0.5,
    changed: true,
  });
  expect(loadConfig(file).decisions.threshold).toBe(0.5);
});

test('shortcut values are canonical, unique, and never take reserved window keys', () => {
  expect(loadConfig(file).shortcuts).toEqual({
    search: 'Mod+K',
    board: 'Mod+1',
    newSession: 'Mod+N',
    switchSession: 'Mod+Shift+K',
    toggleUnread: 'Mod+Shift+U',
  });
  expect(setConfigValue(file, 'shortcuts.search', 'Mod+Shift+P', lockDeps()).value).toBe(
    'Mod+Shift+P',
  );
  for (const value of ['Mod+Q', 'Mod+1', 'K', 'Mod+shift+P']) {
    expect(thrown(() => setConfigValue(file, 'shortcuts.search', value, lockDeps())).code).toBe(
      'invalid_config',
    );
  }
  expect(loadConfig(file).shortcuts.search).toBe('Mod+Shift+P');
  // A profile saved before switchSession existed gets its default.
  expect(loadConfig(file).shortcuts.switchSession).toBe('Mod+Shift+K');
  expect(
    thrown(() => setConfigValue(file, 'shortcuts.switchSession', 'Mod+N', lockDeps())).code,
  ).toBe('invalid_config');
});

test("a profile that bound toggleUnread's key first keeps it, and toggleUnread is unbound", () => {
  writeFileSync(file, 'vault: /tmp/v\nshortcuts:\n  search: Mod+Shift+U\n');
  expect(loadConfig(file).shortcuts).toMatchObject({ search: 'Mod+Shift+U', toggleUnread: '' });
  expect(setConfigValue(file, 'shortcuts.toggleUnread', 'Mod+Shift+J', lockDeps()).value).toBe(
    'Mod+Shift+J',
  );
  expect(loadConfig(file).shortcuts).toMatchObject({
    search: 'Mod+Shift+U',
    toggleUnread: 'Mod+Shift+J',
  });
  // Any other clash is refused, even with the other action absent from the profile.
  writeFileSync(file, 'vault: /tmp/v\n');
  expect(thrown(() => setConfigValue(file, 'shortcuts.board', 'Mod+N', lockDeps())).code).toBe(
    'invalid_config',
  );
});

test('agent launch defaults are unset by default, validate in each agent terms, and unset again', () => {
  expect(loadConfig(file).agents).toEqual({ claude: {}, codex: {}, antigravity: {} });
  expect(setConfigValue(file, 'agents.claude.skipPermissions', 'true', lockDeps()).value).toBe(
    true,
  );
  expect(setConfigValue(file, 'agents.codex.approvalPolicy', 'never', lockDeps()).value).toBe(
    'never',
  );
  expect(setConfigValue(file, 'agents.codex.sandbox', 'workspace-write', lockDeps()).value).toBe(
    'workspace-write',
  );
  expect(setConfigValue(file, 'agents.codex.bypass', 'false', lockDeps()).value).toBe(false);
  expect(setConfigValue(file, 'agents.antigravity.skipPermissions', 'true', lockDeps()).value).toBe(
    true,
  );
  expect(setConfigValue(file, 'agents.antigravity.mode', 'accept-edits', lockDeps()).value).toBe(
    'accept-edits',
  );
  expect(setConfigValue(file, 'agents.antigravity.sandbox', 'true', lockDeps()).value).toBe(true);
  const before = readFileSync(file, 'utf8');
  for (const [path, value] of [
    ['agents.claude.skipPermissions', 'yes please'],
    ['agents.claude.mode', 'plan'],
    ['agents.codex.approvalPolicy', 'untrusted'],
    ['agents.codex.sandbox', 'full'],
    ['agents.antigravity.mode', 'acceptEdits'],
    ['agents.gemini', '{}'],
  ] as const) {
    expect(thrown(() => setConfigValue(file, path, value, lockDeps())).code).toBe('invalid_config');
    expect(readFileSync(file, 'utf8')).toBe(before);
  }
  // The app saves an agent's map whole, so a field it leaves out is back on native config.
  expect(
    setConfigValue(file, 'agents.codex', '{"sandbox": "read-only"}', lockDeps()).value,
  ).toEqual({
    sandbox: 'read-only',
  });
  expect(loadConfig(file).agents.codex).toEqual({ sandbox: 'read-only' });
});

test('vault capture is on by default, and vault.capture on|off sets it beside the vault path', () => {
  expect(loadConfig(file).vaultCapture).toBe(true);
  expect(setConfigValue(file, 'vault.capture', 'off', lockDeps())).toEqual({
    value: false,
    changed: true,
  });
  const config = loadConfig(file);
  expect(config.vaultCapture).toBe(false);
  expect(config.vault).toBe('/tmp/v');
  expect(setConfigValue(file, 'vault.capture', 'true', lockDeps()).value).toBe(true);
  expect(setConfigValue(file, 'vault.capture', 'on', lockDeps()).changed).toBe(false);
  expect(thrown(() => setConfigValue(file, 'vault.capture', 'maybe', lockDeps()))).toMatchObject({
    code: 'invalid_config',
  });
});

test('new sessions open in Terminal (the default) until the profile sets Chat; nothing else is taken', () => {
  writeFileSync(file, 'vault: /tmp/v\n');
  expect(loadConfig(file).terminal.sessionView).toBe('terminal');
  expect(setConfigValue(file, 'terminal.sessionView', 'chat', lockDeps()).value).toBe('chat');
  expect(loadConfig(file).terminal.sessionView).toBe('chat');
  expect(
    thrown(() => setConfigValue(file, 'terminal.sessionView', 'sideways', lockDeps())).code,
  ).toBe('invalid_config');
});
