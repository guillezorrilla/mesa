// @vitest-environment happy-dom
import { DEFAULT_SHORTCUTS, DEFAULT_TERMINAL_PREFERENCES } from '@mesa/core/browser';
import { expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  click,
  envelope,
  fakeBridge,
  filesFound,
  managedRow,
  PROJECTS,
  press,
  renderWithMesa,
  searchFor,
  testBot,
} from '@/lib/testing';

/** A window-wide key, as the app's global shortcuts hear it. */
const pressKey = ({ key = '', ...keys }: KeyboardEventInit) => press(document.body, key, keys);
const keyOnQuery = (key: string) =>
  press(document.querySelector('[data-testid="palette-query"]'), key);
const palette = () => document.querySelector<HTMLElement>('[data-testid="command-palette"]');
const rows = () => [
  ...(palette()?.querySelectorAll<HTMLElement>('[data-testid="palette-hit"]') ?? []),
];
const row = (value: string) => rows().find((hit) => hit.dataset.value === value);
const at = (iso: string, state: 'working' | 'idle' | 'done' | 'waiting-permission') => ({
  lastState: { state, confidence: 0.9, at: iso, source: 'hook' as const },
});
const SESSIONS = [
  managedRow('aaaaaaaa', at('2026-09-25T12:00:00.000Z', 'working')),
  managedRow('bbbbbbbb', at('2026-09-25T13:00:00.000Z', 'idle')),
  managedRow('cccccccc', at('2026-09-25T14:00:00.000Z', 'done')),
];

test('typing selects the best match first, and Enter opens it', async () => {
  const byTestId = await renderWithMesa(
    <App />,
    fakeBridge({ projects: () => envelope(PROJECTS) }).bridge,
  );
  await pressKey({ key: 'k', metaKey: true });
  expect(palette()?.dataset.mode).toBe('all');
  expect((byTestId('palette-query')[0] as HTMLInputElement).getAttribute('placeholder')).toBe(
    'Search commands, settings, projects, bots, sessions...',
  );
  await searchFor('grid');
  expect(rows()[0]?.dataset.value).toBe('navigation:grid');
  expect(rows()[0]?.getAttribute('aria-selected')).toBe('true');
  await keyOnQuery('Enter');
  expect(byTestId('command-palette')).toHaveLength(0);
  expect(byTestId('grid-toolbar')).toHaveLength(1);
});

test('a row triggered by a key shows it, rebound keys included', async () => {
  const shortcuts = { ...DEFAULT_SHORTCUTS, switchSession: 'Mod+Shift+J' };
  await renderWithMesa(
    <App />,
    fakeBridge({
      projects: () => envelope(PROJECTS),
      config: () =>
        envelope({ defaultAgent: 'claude', shortcuts, terminal: DEFAULT_TERMINAL_PREFERENCES }),
    }).bridge,
  );
  await pressKey({ key: 'k', metaKey: true });
  const caption = (value: string) =>
    row(value)
      ?.querySelector('[data-testid="palette-shortcut"] [role="img"]')
      ?.getAttribute('aria-label');
  expect(caption('action:new-session')).toBe('Mod+N');
  expect(caption('action:switch-session')).toBe('Mod+Shift+J');
  expect(caption('action:shortcuts')).toBe('Mod+/');
  expect(row('action:switch-session')?.textContent).toContain('⌘⇧J');
  // Keyboard shortcuts lists it, where it can be rebound.
  await pressKey({ key: 'Escape' });
  await pressKey({ key: '/', metaKey: true });
  const settings = document.querySelector('[data-testid="shortcut-settings"]');
  expect(settings?.textContent).toContain('Switch session');
  expect(settings?.querySelector('[aria-label="Mod+Shift+J"]')).not.toBeNull();
  expect(document.querySelector('[aria-label="Customize Switch session"]')).not.toBeNull();
});

test('a disabled hit renders muted and cannot be chosen', async () => {
  const { bridge, calls } = fakeBridge();
  await renderWithMesa(<App />, bridge);
  await pressKey({ key: 'k', metaKey: true });
  const start = row('action:new-session');
  expect(start?.getAttribute('aria-disabled')).toBe('true');
  expect(start?.textContent).toContain('Add a project first');
  await click(start);
  expect(palette()).not.toBeNull();
  expect(calls.some((call) => call.includes('open'))).toBe(false);
});

test('the switcher lists open sessions, idle before working; Backspace on no text leaves it', async () => {
  await renderWithMesa(
    <App />,
    fakeBridge({
      projects: () => envelope(PROJECTS),
      sessions: () => envelope(SESSIONS),
    }).bridge,
  );
  await pressKey({ key: 'K', metaKey: true, shiftKey: true });
  expect(palette()?.dataset.mode).toBe('sessions');
  expect(document.querySelector('[data-testid="palette-query"]')?.getAttribute('placeholder')).toBe(
    'Switch to a session...',
  );
  expect(rows().map((hit) => hit.dataset.value)).toEqual(['session:bbbbbbbb', 'session:aaaaaaaa']);
  expect(
    rows().map((hit) => hit.querySelector('[data-testid="session-state"]')?.textContent),
  ).toEqual(['idle', 'working']);
  await keyOnQuery('Backspace');
  expect(palette()?.dataset.mode).toBe('all');
  expect(row('navigation:grid')).toBeDefined();
  // Choosing Switch session opens the switcher too.
  await click(row('action:switch-session'));
  expect(palette()?.dataset.mode).toBe('sessions');
  // Typed text finds an ended one, below the open ones.
  await searchFor('lantern');
  expect(rows().map((hit) => hit.dataset.value)).toEqual([
    'session:bbbbbbbb',
    'session:aaaaaaaa',
    'session:cccccccc',
  ]);
});

test('the switcher puts a session waiting on a person first, and #<number> finds its pull request', async () => {
  await renderWithMesa(
    <App />,
    fakeBridge({
      projects: () => envelope(PROJECTS),
      sessions: () =>
        envelope([
          ...SESSIONS,
          managedRow('dddddddd', {
            ...at('2026-09-25T11:00:00.000Z', 'waiting-permission'),
            gitBranch: 'fix/tide-flake',
            pr: { number: 42, state: 'open', url: 'https://github.example/lantern-cove/pull/42' },
          }),
        ]),
    }).bridge,
  );
  await pressKey({ key: 'K', metaKey: true, shiftKey: true });
  expect(rows().map((hit) => hit.dataset.value)).toEqual([
    'session:dddddddd',
    'session:bbbbbbbb',
    'session:aaaaaaaa',
  ]);
  await searchFor('#42');
  expect(rows()[0]?.dataset.value).toBe('session:dddddddd');
  expect(rows()[0]?.textContent).toContain('fix/tide-flake · #42');
});

test('Set up smarter decisions opens Settings on Smarter decisions', async () => {
  await renderWithMesa(<App />, fakeBridge().bridge);
  await pressKey({ key: 'k', metaKey: true });
  await searchFor('smarter');
  expect(rows()[0]?.dataset.value).toBe('setting:smarter-decisions');
  expect(rows()[0]?.textContent).toContain('Set up smarter decisions');
  await keyOnQuery('Enter');
  expect(palette()).toBeNull();
  expect(
    document.querySelector('[aria-label="Settings categories"] [aria-current="page"]')?.textContent,
  ).toBe('Smarter decisions');
});

test('with a project in view its files that fit are a group, and one opens as a tab at the line', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'files find': filesFound('src/tide.ts', 'docs/reef.md'),
    'files open': (args) => envelope({ path: args.at(-1), in: 'mesa', opened: false }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await pressKey({ key: 'k', metaKey: true });
  await searchFor('tide');
  expect(byTestId('palette-file')).toHaveLength(0);
  await pressKey({ key: 'k', metaKey: true });
  await click(byTestId('sidebar-project')[0]);
  await pressKey({ key: 'k', metaKey: true });
  await searchFor('tide:3');
  expect(byTestId('palette-file').map((file) => file.textContent)).toEqual(['tide.tssrc']);
  await click(byTestId('palette-file')[0]);
  expect(byTestId('files-workspace')).toHaveLength(1);
  expect(calls.find((args) => args[1] === 'files' && args[2] === 'open')).toEqual(
    expect.arrayContaining(['--line', '3', 'src/tide.ts']),
  );
});

test('the switcher shows each session agent icon', async () => {
  await renderWithMesa(
    <App />,
    fakeBridge({
      projects: () => envelope(PROJECTS),
      sessions: () =>
        envelope([
          managedRow('aaaaaaaa', { ...at('2026-09-25T13:00:00.000Z', 'idle'), agent: 'codex' }),
          managedRow('bbbbbbbb', {
            ...at('2026-09-25T12:00:00.000Z', 'working'),
            agent: 'antigravity',
          }),
        ]),
    }).bridge,
  );
  await pressKey({ key: 'K', metaKey: true, shiftKey: true });
  expect(rows().map((hit) => hit.querySelector('[data-logo]')?.getAttribute('data-logo'))).toEqual([
    'codex',
    'antigravity',
  ]);
});

test.each([
  ['a screen', 'grid', 'Grid'],
  ['a command', 'switch-session', 'Switch session'],
])(
  'a bot is found by its name and opens its chat, also one named like %s',
  async (_, name, label) => {
    const { bridge, calls } = fakeBridge({
      projects: () => envelope(PROJECTS),
      'bots list': () => envelope([testBot(name, { project: 'lantern-cove' })]),
      'bots chat': () => envelope({ id: 'cccccccc', started: false }),
    });
    await renderWithMesa(<App />, bridge);
    await pressKey({ key: 'k', metaKey: true });
    await searchFor('bot');
    expect(row(`bot:${name}`)?.textContent).toContain(`${label}Bot in lantern-cove`);
    await click(row(`bot:${name}`));
    expect(palette()).toBeNull();
    expect(calls.filter((call) => call.includes('chat') && call.includes('bots'))).toEqual([
      ['--json', 'bots', 'chat', '--', name],
    ]);
  },
);
