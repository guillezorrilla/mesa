// @vitest-environment happy-dom
import type { Config, ProjectRow, TreeRow } from '@mesa/core';
import {
  DEFAULT_SHORTCUTS,
  DEFAULT_TERMINAL_PREFERENCES,
  GENERAL_PROJECT,
  TERMINAL_PRESETS,
} from '@mesa/core/browser';
import { act } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import { CONFIRMATION_MS } from '@/components/status/Toast';
import {
  asking,
  busy,
  choose,
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  fakeSessionEvents,
  fakeTerminals,
  fill,
  foreignRow,
  impactReport,
  managedRow,
  menuItems,
  nativeResponse,
  PROJECTS,
  press,
  renderWithMesa,
  report,
  searchFor,
  sessionAction,
  toasts,
  toastTexts,
} from '@/lib/testing';
import { App } from './App';

/** Opens the open project's tab `name`. */
const openTab = (name: string) =>
  click(
    [...document.querySelectorAll<HTMLButtonElement>('nav[aria-label$=" tabs"] button')].find(
      (tab) => tab.textContent === name,
    ),
  );
/** Opens the selected session's Replies pane and returns it. */
const openReplies = async () => {
  await click(document.querySelector<HTMLElement>('button[aria-label="Side pane"]') ?? undefined);
  await click(
    document.querySelector<HTMLElement>('[aria-label="Side panels"] [aria-label="Replies"]') ??
      undefined,
  );
  return document.querySelector('section[aria-label="Replies"]') as HTMLElement;
};
const openProject = async (byTestId: (id: string) => HTMLElement[], index = 0) => {
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find(
      (tab) => tab.textContent === 'Projects',
    ),
  );
  await click(byTestId('sidebar-project')[index]);
};

// The sidebar keeps its width in localStorage; each test starts from the default.
beforeEach(() => localStorage.clear());

test('sidebar opens a project workspace and its Skills tab', async () => {
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  expect(byTestId('project-workspace')[0]?.textContent).toContain('/src/lantern-cove');
  expect(byTestId('project-active-session')[0]?.getAttribute('aria-label')).toContain('aaaaaaaa');
  expect(
    [...document.querySelectorAll('nav[aria-label="lantern-cove tabs"] button')].map(
      (tab) => tab.textContent,
    ),
  ).toEqual([
    'overview',
    'Context',
    'tickets',
    'reviews',
    'git',
    'files',
    'vault',
    'impact',
    'skills',
    'instructions',
    'automations',
  ]);
  await click(
    [...(byTestId('project-workspace')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent?.toLowerCase() === 'skills',
    ),
  );
  expect(byTestId('project-workspace')[0]?.textContent).toContain('No skills found.');
  await click(
    [...(byTestId('skills-workspace')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent === 'Coding agents',
    ),
  );
  expect(byTestId('doctor-panel')).toHaveLength(1);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find(
      (tab) => tab.textContent === 'Projects',
    ),
  );
  await click(byTestId('sidebar-project')[0]);
  await click(byTestId('project-sort')[0]);
  expect(byTestId('projects-screen')).toHaveLength(0);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
      (item) => item.textContent?.trim() === 'Most visited',
    ),
  );
  expect(byTestId('project-workspace')).toHaveLength(1);
});

test('global shortcuts open from the top bar with either sidebar layout, without footer duplicates', async () => {
  const { bridge } = fakeBridge({
    notifications: () => envelope([]),
    help: () => envelope([]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  for (const collapsed of [false, true]) {
    if (collapsed) {
      await click(
        document.querySelector<HTMLElement>('[aria-label="Collapse sidebar"]') ?? undefined,
      );
    }
    expect(
      byTestId('workspace-sidebar')[0]?.querySelectorAll(
        ':scope > div:last-child [aria-label="Projects"], :scope > div:last-child [aria-label="Help"]',
      ),
    ).toHaveLength(0);
    // No Analytics: Cost opens the usage window.
    expect(byTestId('nav-usage')).toHaveLength(0);
    for (const [id, label, panel] of [
      ['cost', 'Cost', 'usage-panel'],
      ['inbox', 'Notifications', 'inbox-panel'],
    ] as const) {
      const buttons = byTestId(`nav-${id}`);
      expect(buttons).toHaveLength(1);
      expect(buttons[0]?.closest('header')).not.toBeNull();
      expect(buttons[0]?.closest('aside')).toBeNull();
      expect(buttons[0]?.getAttribute('aria-label')).toBe(label);
      await click(buttons[0]);
      expect(byTestId(panel)).toHaveLength(1);
      // The usage window and the notifications menu open over the view and close on Escape.
      await act(async () =>
        document.activeElement?.dispatchEvent(
          new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }),
        ),
      );
      expect(byTestId(panel)).toHaveLength(0);
    }
  }
});

test('the sidebar Automations button counts runs waiting for approval', async () => {
  const rule = {
    name: 'Standup',
    project: 'lantern-cove',
    enabled: true,
    when: 'cron',
    cron: '0 9 * * 1-5',
    run: 'refresh',
    guardrail: 'ask',
  };
  const run = (id: string, status: string) => ({
    id,
    rule,
    trigger: { kind: 'cron', at: '2026-10-02T09:00:00Z' },
    status,
    approved: false,
  });
  const { bridge } = fakeBridge({
    notifications: () => envelope([]),
    'automations status': () =>
      envelope({
        installed: true,
        loaded: true,
        runs: [
          run('01ARZ3NDEKTSV4RRFFQ69G5FAV', 'pending'),
          run('01ARZ3NDEKTSV4RRFFQ69G5FAW', 'pending'),
          run('01ARZ3NDEKTSV4RRFFQ69G5FAX', 'done'),
        ],
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const automations = byTestId('nav-automations')[0];
  expect(automations?.getAttribute('aria-label')).toBe('Automations, 2 waiting');
  expect(automations?.textContent).toBe('2');
});

test('Settings > Keyboard Shortcuts opens the shortcuts dialog', async () => {
  const byTestId = await renderWithMesa(<App />, fakeBridge().bridge);
  await click(byTestId('open-settings')[0]);
  await click(
    [
      ...document.querySelectorAll<HTMLButtonElement>('[aria-label="Settings categories"] button'),
    ].find((button) => button.textContent === 'Terminal & Editor'),
  );
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'Customize',
    ),
  );
  expect(byTestId('settings')).toHaveLength(0);
  expect(byTestId('shortcut-settings')).toHaveLength(1);
});

test('Help is a menu of keyboard shortcuts, the command reference, Send feedback and About Mesa; Cmd+/ opens shortcuts', async () => {
  const byTestId = await renderWithMesa(<App />, fakeBridge({ help: () => envelope([]) }).bridge);
  const items = () =>
    [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].map((item) =>
      item.textContent?.trim(),
    );
  await click(byTestId('nav-help')[0]);
  expect(items()).toEqual([
    'Keyboard shortcuts(⌘/)',
    'Command reference',
    'Send feedback',
    'About Mesa',
  ]);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((item) =>
      item.textContent?.includes('Keyboard shortcuts'),
    ),
  );
  expect(byTestId('shortcut-settings')[0]?.textContent).toContain('Go to file⌘P');
  await act(async () =>
    document.activeElement?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }),
    ),
  );
  expect(byTestId('shortcut-settings')).toHaveLength(0);
  await act(async () => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '/', metaKey: true }));
  });
  expect(byTestId('shortcut-settings')).toHaveLength(1);
});

test('the sidebar Add project menu keeps the selected project open and refreshes after Add', async () => {
  let registered = false;
  const { bridge, calls } = fakeBridge({
    projects: () =>
      envelope(
        registered
          ? [...PROJECTS, { ...PROJECTS[0], name: 'sunset', label: 'sunset', path: '/src/sunset' }]
          : PROJECTS,
      ),
    register: () => {
      registered = true;
      return envelope({ name: 'sunset', receipt: null });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge, fakePlatform({ folder: '/src/sunset' }));
  await openProject(byTestId);
  const addTrigger = document.querySelector<HTMLElement>('[aria-label="Add project"]');
  await click(addTrigger ?? undefined);
  const items = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
  expect(items.map((item) => item.textContent?.trim())).toEqual([
    'Add project',
    'Import workspace',
    'Find from sessions',
  ]);
  await click(items[0]);
  expect(byTestId('add-project-dialog')).toHaveLength(1);
  expect(byTestId('project-workspace')).toHaveLength(1);
  expect(byTestId('projects-screen')).toHaveLength(0);
  await click(
    document.querySelector<HTMLElement>('[aria-label="Choose project folder"]') ?? undefined,
  );
  expect(calls.some((args) => args[1] === 'register')).toBe(false);
  await click(byTestId('register-folder')[0]);
  expect(byTestId('add-project-dialog')).toHaveLength(0);
  expect(
    byTestId('sidebar-project').some((element) => element.textContent?.includes('sunset')),
  ).toBe(true);
  await act(async () => new Promise((resolve) => setTimeout(resolve, 0)));
  expect(document.activeElement).toBe(addTrigger);
});

test('a session of a project registered outside the app shows under it once the projects are read again', async () => {
  let reads = 0;
  const { bridge } = fakeBridge({
    projects: () => {
      reads++;
      const sunset = { ...PROJECTS[0], name: 'sunset', label: 'sunset', path: '/src/sunset' };
      return envelope(reads === 1 ? PROJECTS : [...PROJECTS, sunset]);
    },
    sessions: () =>
      envelope([
        managedRow('aaaaaaaa', { project: 'sunset' }),
        managedRow('bbbbbbbb', { project: 'gone' }),
      ]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(
    byTestId('sidebar-project').some((element) => element.textContent?.includes('sunset')),
  ).toBe(true);
  // A name that stays unknown is asked for once, not on every look.
  expect(reads).toBeLessThan(6);
});

test('the sidebar Add project menu finds projects from native sessions', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    discover: () =>
      envelope({
        since: '2026-08-25T12:00:00.000Z',
        days: 30,
        projects: [],
        live: [],
        conversations: [],
        total: 0,
        truncated: false,
        unsupported: [],
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(document.querySelector<HTMLElement>('[aria-label="Add project"]') ?? undefined);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (item) => item.textContent?.trim() === 'Find from sessions',
    ),
  );
  expect(byTestId('discovery-dialog')).toHaveLength(1);
  expect(calls).toContainEqual(['--json', 'discover']);
});

test('sidebar opens Map without creating a missing saved map', async () => {
  const { bridge, calls } = fakeBridge({
    'vault list': () => envelope({ vault: '/h/vault', total: 0, items: [] }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-map')[0]);
  expect(byTestId('map-screen')[0]?.textContent).toContain('No map yet. Use Update map.');
  expect(calls.some((args) => args[1] === 'map')).toBe(false);
});

test('the title bar opens the Office, where the board sessions sit', async () => {
  const { bridge } = fakeBridge({});
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-office')[0]);
  expect(byTestId('office-screen')).toHaveLength(1);
  expect(byTestId('nav-office')[0]?.getAttribute('aria-current')).toBe('page');
});

test('the title bar opens Impact from its first shortcut, before Cost; the sidebar has none', async () => {
  const { bridge, calls } = fakeBridge({
    impact: () => envelope(impactReport()),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const [impact] = byTestId('nav-impact');
  expect(byTestId('nav-impact')).toHaveLength(1);
  expect(impact?.closest('header')).not.toBeNull();
  expect(impact?.closest('aside')).toBeNull();
  expect(impact?.getAttribute('aria-label')).toBe('Impact');
  expect(impact?.nextElementSibling?.getAttribute('data-testid')).toBe('nav-cost');
  await click(impact);
  expect(byTestId('impact-summary')[0]?.textContent).toBe('Nothing yet.');
  expect(byTestId('nav-impact')[0]?.getAttribute('aria-current')).toBe('page');
  expect(calls).toContainEqual(['--json', 'impact', '--days', '7']);
});

test('project Skills and Instructions tabs preview and save only through their checked commands', async () => {
  const skillId = '/src/lantern-cove/.claude/skills/sunset-map';
  const instructionId = '/src/lantern-cove/AGENTS.md';
  const revision = 'a'.repeat(64);
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([]),
    'skills list': () =>
      envelope([
        {
          id: skillId,
          path: skillId,
          name: 'sunset-map',
          description: 'Fictional map',
          source: 'repo',
          scope: 'project',
          providers: ['claude'],
          enabled: true,
          supportFiles: ['reference.md'],
          writable: true,
          conflicts: [],
        },
      ]),
    'skills read': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: skillId, registered: false },
        path: 'SKILL.md',
        text: '# Sunset map\n',
        revision,
        lines: 2,
      }),
    'skills write': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: skillId, registered: false },
        path: 'SKILL.md',
        action: 'write',
        revision: 'b'.repeat(64),
        receipt: null,
      }),
    'instructions list': () =>
      envelope([
        {
          id: instructionId,
          path: instructionId,
          name: 'AGENTS.md',
          scope: 'project',
          providers: ['claude', 'codex', 'antigravity'],
          writable: true,
        },
      ]),
    'instructions read': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: '/src/lantern-cove', registered: false },
        path: 'AGENTS.md',
        text: '# Instructions\n',
        revision,
        lines: 2,
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (b) => b.textContent === 'skills',
    ),
  );
  expect(byTestId('skills-workspace')[0]?.textContent).toContain('sunset-map');
  expect(byTestId('skills-workspace')[0]?.textContent).not.toContain('Run skill');
  await click(
    [
      ...(byTestId('skills-workspace')[0]?.querySelectorAll<HTMLButtonElement>('button') ?? []),
    ].find((b) => b.textContent?.includes('sunset-map')),
  );
  // The page reads the skill first; Edit opens it in the editor.
  expect(byTestId('skills-workspace')[0]?.querySelector('h1')?.textContent).toBe('Sunset map');
  await click(
    [
      ...(byTestId('skills-workspace')[0]?.querySelectorAll<HTMLButtonElement>('button') ?? []),
    ].find((b) => b.textContent?.trim() === 'Edit'),
  );
  expect((byTestId('file-editor-text')[0] as HTMLTextAreaElement).value).toBe('# Sunset map\n');
  await act(async () => {
    const editor = byTestId('file-editor-text')[0] as HTMLTextAreaElement;
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(
      editor,
      '# Updated map\n',
    );
    editor.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await click(
    [
      ...(byTestId('skills-workspace')[0]?.querySelectorAll<HTMLButtonElement>('button') ?? []),
    ].find((b) => b.textContent?.trim() === 'Save'),
  );
  expect(calls).toContainEqual([
    '--json',
    'skills',
    'write',
    '--project',
    'lantern-cove',
    '--file',
    'SKILL.md',
    '--text=# Updated map\n',
    '--revision',
    revision,
    '--',
    skillId,
  ]);
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (b) => b.textContent === 'instructions',
    ),
  );
  expect(byTestId('instructions-workspace')[0]?.textContent).toContain('AGENTS.md');
  await click(
    [
      ...(byTestId('instructions-workspace')[0]?.querySelectorAll<HTMLButtonElement>('button') ??
        []),
    ].find((b) => b.textContent?.includes('AGENTS.md')),
  );
  expect((byTestId('file-editor-text')[0] as HTMLTextAreaElement).value).toBe('# Instructions\n');
  expect(calls).toContainEqual([
    '--json',
    'instructions',
    'read',
    '--project',
    'lantern-cove',
    '--',
    instructionId,
  ]);
});

test('a project folder that is not a Git repository opens without a Git badge or a toast', async () => {
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'git status': () => failure('not a Git repository'),
    'worktrees list': () => envelope([]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  expect(
    document.querySelector('nav[aria-label="lantern-cove tabs"] button:nth-child(5)')?.textContent,
  ).toBe('git');
  expect(toasts(byTestId)).toEqual([]);
});

test('project Skills scope filters show how many skills each holds', async () => {
  const skill = (name: string, scope: 'global' | 'plugin' | 'project') => ({
    id: `/h/${name}`,
    name,
    description: '',
    source: scope === 'project' ? 'repo' : scope,
    scope,
    path: `/h/${name}`,
    providers: ['claude'],
    enabled: true,
    supportFiles: [],
    writable: true,
    conflicts: [],
    disabledFor: [],
    precedence: 'only-discovered-source',
  });
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'skills list': () =>
      envelope([
        skill('tide-chart', 'global'),
        skill('harbour-map', 'plugin'),
        skill('sunset-map', 'project'),
      ]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...(byTestId('project-workspace')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent === 'skills',
    ),
  );
  const scopes = () => [
    ...(byTestId('skills-workspace')[0]?.querySelectorAll<HTMLButtonElement>('fieldset button') ??
      []),
  ];
  // All is the person's own skills; a plugin's skill has its own tab.
  expect(scopes().map((button) => button.textContent)).toEqual([
    'all (2)',
    'global (1)',
    'project (1)',
    'plugins (1)',
  ]);
  await click(scopes()[2]);
  expect(byTestId('skills-workspace')[0]?.textContent).toContain('sunset-map');
  expect(byTestId('skills-workspace')[0]?.textContent).not.toContain('tide-chart');
});

test('project Skills can enable a shipped skill through the project policy and sync it', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'skills list': () =>
      envelope([
        {
          id: '/library/session-summary',
          path: '/library/session-summary',
          name: 'session-summary',
          description: 'Summarize an invented session',
          source: 'mesa',
          scope: 'mesa',
          providers: ['claude', 'codex', 'antigravity'],
          enabled: false,
          supportFiles: [],
          writable: false,
          conflicts: [],
          disabledFor: [],
          precedence: 'only-discovered-source',
        },
      ]),
    'skills read': () =>
      envelope({ path: 'SKILL.md', text: '# Summary\n', revision: 'a'.repeat(64), lines: 2 }),
    'skills set': () =>
      envelope({ project: 'lantern-cove', name: 'session-summary', enabled: true }),
    'skills sync': () => envelope({ added: [], removed: [], kept: [], conflicts: [], unknown: [] }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (b) => b.textContent === 'skills',
    ),
  );
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('fieldset button')].find((b) =>
      b.textContent?.startsWith('mesa'),
    ),
  );
  await click(
    [
      ...(byTestId('skills-workspace')[0]?.querySelectorAll<HTMLButtonElement>('button') ?? []),
    ].find((b) => b.textContent?.includes('session-summary')),
  );
  await click(
    [
      ...(byTestId('skills-workspace')[0]?.querySelectorAll<HTMLButtonElement>('button') ?? []),
    ].find((b) => b.textContent === 'Enable in project'),
  );
  expect(calls).toContainEqual([
    '--json',
    'skills',
    'set',
    '--enabled',
    'true',
    '--',
    'lantern-cove',
    'session-summary',
  ]);
  expect(calls).toContainEqual(['--json', 'skills', 'sync', '--', 'lantern-cove']);
});

test('project Skills does not offer to disable a skill inherited from the profile', async () => {
  const defaults = (await fakeBridge().bridge(['--json', 'config', 'get'])) as {
    data: Config;
  };
  const { bridge } = fakeBridge({
    projects: () => envelope([{ ...PROJECTS[0], skills: ['session-summary'] }]),
    config: () => envelope({ ...defaults.data, skills: ['session-summary'] }),
    'skills list': () =>
      envelope([
        {
          id: '/library/session-summary',
          path: '/library/session-summary',
          name: 'session-summary',
          description: 'Summarize a session',
          source: 'mesa',
          scope: 'mesa',
          providers: ['claude', 'codex', 'antigravity'],
          enabled: true,
          supportFiles: [],
          writable: false,
          conflicts: [],
        },
      ]),
    'skills read': () =>
      envelope({ path: 'SKILL.md', text: '# Summary\n', revision: 'a'.repeat(64), lines: 2 }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click([...document.querySelectorAll('button')].find((b) => b.textContent === 'skills'));
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('fieldset button')].find((b) =>
      b.textContent?.startsWith('mesa'),
    ),
  );
  await click(
    [
      ...(byTestId('skills-workspace')[0]?.querySelectorAll<HTMLButtonElement>('button') ?? []),
    ].find((b) => b.textContent?.includes('session-summary')),
  );
  const text = byTestId('skills-workspace')[0]?.textContent ?? '';
  expect(text).toContain('Remove project override');
  expect(text).toContain('Enabled by the profile in every project.');
  expect(text).not.toContain('Disable in project');
});

test('project Skills leaves agent-guidelines to Settings while sessions.guidelines is on', async () => {
  const defaults = (await fakeBridge().bridge(['--json', 'config', 'get'])) as {
    data: Config;
  };
  const { bridge } = fakeBridge({
    projects: () => envelope([PROJECTS[0]]),
    config: () => envelope(defaults.data),
    'skills list': () =>
      envelope([
        {
          id: '/library/agent-guidelines',
          path: '/library/agent-guidelines',
          name: 'agent-guidelines',
          description: 'Habits learned from real sessions',
          source: 'mesa',
          scope: 'mesa',
          providers: ['claude', 'codex', 'antigravity'],
          enabled: true,
          supportFiles: [],
          writable: false,
          conflicts: [],
        },
      ]),
    'skills read': () =>
      envelope({ path: 'SKILL.md', text: '# Guidelines\n', revision: 'a'.repeat(64), lines: 2 }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click([...document.querySelectorAll('button')].find((b) => b.textContent === 'skills'));
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('fieldset button')].find((b) =>
      b.textContent?.startsWith('mesa'),
    ),
  );
  await click(
    [
      ...(byTestId('skills-workspace')[0]?.querySelectorAll<HTMLButtonElement>('button') ?? []),
    ].find((b) => b.textContent?.includes('agent-guidelines')),
  );
  const text = byTestId('skills-workspace')[0]?.textContent ?? '';
  expect(text).toContain('Enabled in every project by Settings > Sessions > Agent guidelines.');
  expect(text).not.toContain('in profile');
  expect(text).not.toContain('in project');
});

test('project Skills lists the vault and Obsidian skills Mesa ships, with their NOTICE', async () => {
  const shipped = (name: string, enabled: boolean, supportFiles: string[]) => ({
    id: `/library/${name}`,
    path: `/library/${name}`,
    name,
    description: `The invented ${name} skill`,
    source: 'mesa',
    scope: 'mesa',
    providers: ['claude', 'codex', 'antigravity'],
    enabled,
    supportFiles,
    writable: false,
    readOnlyReason: 'Mesa ships this skill',
    conflicts: [],
    disabledFor: [],
    precedence: 'only-discovered-source',
  });
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'skills list': () =>
      envelope([
        shipped('json-canvas', false, ['NOTICE', 'references/EXAMPLES.md']),
        shipped('mesa-vault', true, []),
        shipped('obsidian-bases', false, ['NOTICE', 'references/FUNCTIONS_REFERENCE.md']),
        shipped('obsidian-cli', false, ['NOTICE']),
        shipped('obsidian-markdown', false, ['NOTICE', 'references/CALLOUTS.md']),
      ]),
    'skills read': () =>
      envelope({ path: 'SKILL.md', text: '# Obsidian CLI\n', revision: 'a'.repeat(64), lines: 2 }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click([...document.querySelectorAll('button')].find((b) => b.textContent === 'skills'));
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('fieldset button')].find((b) =>
      b.textContent?.startsWith('mesa'),
    ),
  );
  const card = (name: string) =>
    [
      ...(byTestId('skills-workspace')[0]?.querySelectorAll<HTMLButtonElement>('button') ?? []),
    ].find((b) => b.textContent?.startsWith(name));
  expect(card('mesa-vault')?.textContent).toContain('Enabled');
  for (const name of ['obsidian-markdown', 'obsidian-bases', 'json-canvas', 'obsidian-cli']) {
    expect(card(name)?.textContent).toContain('Off');
  }
  await click(card('obsidian-cli'));
  const text = byTestId('skills-workspace')[0]?.textContent ?? '';
  expect(text).toContain('Read-only: Mesa ships this skill');
  expect(
    [...(byTestId('skills-workspace')[0]?.querySelectorAll('button') ?? [])].map(
      (b) => b.textContent,
    ),
  ).toEqual(expect.arrayContaining(['SKILL.md', 'NOTICE', 'Enable in profile']));
});

test('project native history imports a Codex conversation through the existing session action', async () => {
  const nativeId = '01a0e14e-be41-72f1-a81b-e25d2198602a';
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([]),
    history: () =>
      envelope({
        rows: [
          {
            agent: 'codex',
            id: nativeId,
            cwd: '/src/lantern-cove',
            updatedAt: '2026-09-20T12:00:00.000Z',
            name: 'Tide tables',
          },
        ],
        total: 1,
        unsupported: [{ agent: 'antigravity', reason: 'No qualified native CLI history source' }],
      }),
    'history search': () =>
      envelope({
        hits: [
          {
            agent: 'codex',
            id: nativeId,
            cwd: '/src/lantern-cove',
            role: 'user',
            excerpt: 'Find harbor charts',
          },
        ],
        filesSearched: 1,
        truncated: false,
        unsupported: [{ agent: 'antigravity', reason: 'No qualified native CLI history source' }],
      }),
    adopt: () => envelope({ ...managedRow('eeeeeeee'), id: 'eeeeeeee' }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...(byTestId('project-workspace')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent === 'Native history',
    ),
  );
  expect(byTestId('native-history')[0]?.textContent).toContain(nativeId);
  expect(byTestId('native-history-name')[0]?.textContent).toContain('Tide tables');
  await act(async () => {
    const query = byTestId('native-history-query')[0] as HTMLInputElement;
    query.value = 'harbor';
    query.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await click(
    [...(byTestId('native-history')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent === 'Search',
    ),
  );
  expect(calls).toContainEqual(['--json', 'history', 'search', '--', 'lantern-cove', 'harbor']);
  expect(byTestId('native-history-results')[0]?.textContent).toContain('Find harbor charts');
  await click(
    [...(byTestId('native-history')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent === 'Import',
    ),
  );
  expect(byTestId('native-import-dialog')[0]?.textContent).toContain('End the session');
  await click(byTestId('native-import-submit')[0]);
  expect(calls).toContainEqual(['--json', 'adopt', '--project', 'lantern-cove', '--', nativeId]);
});

test('project and session show scoped decisions and note changes with exact Obsidian targets', async () => {
  const decision = {
    path: 'receipts/decision.md',
    summary: 'Chose the release plan',
    receipt: {
      id: '01TEST00000000000000000001',
      kind: 'decision',
      status: 'ok',
      started: '2026-09-24T12:00',
      inputs: { rationale: 'The migration must stay reversible' },
      outputs: {},
      decisions: [{ question: 'ship', answer: 'yes' }],
    },
  };
  const change = {
    path: 'receipts/change.md',
    summary: 'Updated project brief',
    receipt: {
      id: '01TEST00000000000000000002',
      kind: 'vault-change',
      status: 'ok',
      started: '2026-09-24T12:01',
      inputs: {},
      outputs: { target: 'projects/lantern-cove.md' },
      decisions: [],
    },
  };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
    receipts: (args) =>
      envelope(
        args.includes('--session')
          ? args.includes('decision')
            ? [decision]
            : []
          : args.includes('decision')
            ? [decision]
            : args.includes('vault-change')
              ? [change]
              : [],
      ),
    'vault open': () => envelope({ opened: true, method: 'uri', target: 'obsidian://open' }),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({ terminal: fakeTerminals().host }),
  );
  await openProject(byTestId);
  await openTab('vault');
  expect(byTestId('knowledge-context')[0]?.textContent).toContain(
    'The migration must stay reversible',
  );
  expect(byTestId('knowledge-context')[0]?.textContent).toContain('projects/lantern-cove.md');
  await click(
    byTestId('knowledge-context')[0]?.querySelector<HTMLButtonElement>(
      '[aria-label="Open projects/lantern-cove.md in Obsidian"]',
    ) ?? undefined,
  );
  expect(calls).toContainEqual(['--json', 'vault', 'open', '--', 'projects/lantern-cove.md']);
  await openTab('overview');
  await click(byTestId('project-active-session')[0]);
  const details = document.querySelector('[aria-label="Session details"]')?.closest('details');
  await act(async () => {
    if (details) details.open = true;
    details?.dispatchEvent(new Event('toggle'));
  });
  expect(byTestId('knowledge-context')[0]?.textContent).toContain('Chose the release plan');
  expect(byTestId('knowledge-context')[0]?.textContent).not.toContain('Updated project brief');
});

test("a note in the project's vault overview opens in the Vault screen, selected", async () => {
  const note = {
    path: 'wiki/currents.md',
    kind: 'markdown',
    category: 'wiki',
    project: 'lantern-cove',
    size: 10,
    modified: '2026-09-24T12:00:00.000Z',
  };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'vault context': () =>
      envelope({
        project: 'lantern-cove',
        hub: null,
        index: [],
        notes: [{ path: note.path, title: 'Currents', modified: note.modified }],
        decisions: [],
        goals: [],
        more: '',
      }),
    'vault list': () => envelope({ vault: '/h/vault', total: 1, items: [note] }),
    'vault read': () =>
      envelope({
        ...note,
        uri: 'obsidian://open?vault=vault&file=wiki%2Fcurrents.md',
        backlinks: [],
        preview: 'markdown',
        frontmatter: {},
        body: '# Currents\n',
        links: [],
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await openTab('vault');
  await click(byTestId('vault-overview-note')[0]);
  expect(byTestId('vault-panel')).toHaveLength(1);
  expect(byTestId('vault-item')[0]?.querySelector('[data-fact="Path"]')?.textContent).toBe(
    'wiki/currents.md',
  );
  expect(calls).toContainEqual(['--json', 'vault', 'read', '--', 'wiki/currents.md']);
});

test('project Git tab reads selected checkout status through the CLI bridge', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'git status': (args) =>
      envelope({
        checkout: {
          project: 'lantern-cove',
          path: args.includes('--checkout') ? '/h/feature' : '/h/src/lantern-cove',
          registered: !args.includes('--checkout'),
        },
        branch: 'main',
        changes: [{ path: 'changed.txt', index: ' ', workingTree: 'M' }],
      }),
    'git diff': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true },
        staged: false,
        path: 'changed.txt',
        patch: '@@ -1 +1 @@\n-old\n+new\n',
        rows: [
          { kind: 'meta', left: '@@ -1 +1 @@', right: '@@ -1 +1 @@' },
          { kind: 'change', left: 'old', right: 'new', oldLine: 1, newLine: 1 },
        ],
      }),
    'worktrees list': () =>
      envelope([
        { path: '/h/src/lantern-cove', main: true, state: 'ready', holders: [] },
        { path: '/h/feature', main: false, state: 'ready', holders: [] },
      ]),
    sessions: () =>
      envelope([managedRow('aaaaaaaa', { worktree: { path: '/h/feature', branch: 'feature' } })]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll('button')].find((button) => button.textContent === 'git1'),
  );
  expect(document.querySelector('[aria-label="Changed files"]')?.textContent).toContain(
    'changed.txt',
  );
  // The first change opens on its own, side by side, against the whole file, its hunk band first.
  expect(byTestId('git-side-diff')[0]?.textContent).toBe('@@ -1,1 +1,1 @@Stage hunk1old1new');
  expect(calls.some((args) => args.includes('diff') && args.includes('--full'))).toBe(true);
  await click(document.querySelector<HTMLButtonElement>('[aria-label="Inline diff"]') ?? undefined);
  expect(byTestId('git-inline-diff')[0]?.textContent).toBe('@@ -1,1 +1,1 @@Stage hunk1-old1+new');
  expect(calls.some((args) => args.includes('status') && args.includes('lantern-cove'))).toBe(true);
  const checkout = document.querySelector<HTMLSelectElement>('[aria-label="Checkout"]');
  expect(checkout?.options).toHaveLength(2);
  await act(async () => {
    if (checkout) {
      checkout.value = '/h/feature';
      checkout.dispatchEvent(new Event('change', { bubbles: true }));
    }
  });
  expect(calls.some((args) => args.includes('--checkout') && args.includes('/h/feature'))).toBe(
    true,
  );
});

test('project Files tab edits through the bridge, previews inert Markdown, and protects dirty navigation', async () => {
  let text = '# Guide\nsecond line\n';
  let revision = 'a'.repeat(64);
  const checkout = { project: 'lantern-cove', path: '/src/lantern-cove', registered: true };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'files tree': () =>
      envelope({
        checkout,
        entries: [
          { path: 'docs', kind: 'directory', depth: 0 },
          { path: 'docs/guide.md', kind: 'file', depth: 1 },
        ],
        truncated: false,
      }),
    'files read': () =>
      envelope({
        checkout,
        path: 'docs/guide.md',
        text,
        revision,
        lines: text.split('\n').length,
        targetLine: 2,
      }),
    'files write': (args) => {
      text = (args.find((arg) => arg.startsWith('--text=')) ?? '').slice(7);
      revision = 'b'.repeat(64);
      return envelope({
        checkout,
        path: 'docs/guide.md',
        revision,
        action: 'write',
        receipt: null,
      });
    },
    'files search': () =>
      envelope({
        checkout,
        query: 'second',
        mode: 'content',
        hits: [{ path: 'docs/guide.md', line: 2, preview: 'second line' }],
        truncated: false,
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'files',
    ),
  );
  expect(byTestId('files-workspace')).toHaveLength(1);
  // Folders start closed.
  expect(document.querySelector('[aria-label="File tree"]')?.textContent).toBe('docs');
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="File tree"] button')].find(
      (button) => button.textContent === 'docs',
    ),
  );
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="File tree"] button')].find(
      (button) => button.textContent === 'guide.md',
    ),
  );
  expect((byTestId('file-editor-text')[0] as HTMLTextAreaElement).value).toBe(text);
  await act(async () => {
    const editor = byTestId('file-editor-text')[0] as HTMLTextAreaElement;
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(
      editor,
      '# Edited\n<script>alert(1)</script>\n![remote](https://example.com/track.png)',
    );
    editor.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'git',
    ),
  );
  expect(byTestId('file-leave-dialog')).toHaveLength(1);
  await click(
    [
      ...document.querySelectorAll<HTMLButtonElement>('[data-testid="file-leave-dialog"] button'),
    ].find((button) => button.textContent === 'Cancel'),
  );
  expect(byTestId('files-workspace')).toHaveLength(1);
  await click(byTestId('project-sort')[0]);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
      (item) => item.textContent?.trim() === 'Most visited',
    ),
  );
  expect(byTestId('files-workspace')).toHaveLength(1);
  expect(byTestId('file-navigation-dialog')).toHaveLength(0);
  await click(byTestId('nav-doctor')[0]);
  expect(byTestId('file-navigation-dialog')).toHaveLength(1);
  await click(
    [
      ...document.querySelectorAll<HTMLButtonElement>(
        '[data-testid="file-navigation-dialog"] button',
      ),
    ].find((button) => button.textContent === 'Cancel'),
  );
  expect(byTestId('files-workspace')).toHaveLength(1);
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'Preview',
    ),
  );
  expect(byTestId('markdown-preview')[0]?.querySelector('h1')?.textContent).toBe('Edited');
  expect(byTestId('markdown-preview')[0]?.querySelector('script,img')).toBeNull();
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'Save',
    ),
  );
  expect(
    calls.some(
      (args) => args[1] === 'files' && args[2] === 'write' && args.includes('a'.repeat(64)),
    ),
  ).toBe(true);
  expect(text).toContain('# Edited');
  await click(document.querySelector<HTMLButtonElement>('[aria-label="Close"]') ?? undefined);
  expect(byTestId('file-editor-text')).toHaveLength(0);
});

test('project Files tab searches, jumps to an exact line, and exposes checked file mutations', async () => {
  const checkout = { project: 'lantern-cove', path: '/src/lantern-cove', registered: true };
  const files = new Map([['docs/guide.md', 'first\nsecond line\n']]);
  const revision = 'a'.repeat(64);
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'files tree': () =>
      envelope({
        checkout,
        entries: [
          { path: 'docs', kind: 'directory', depth: 0 },
          ...[...files.keys()].map((path) => ({ path, kind: 'file', depth: 1 })),
        ],
        truncated: false,
      }),
    'files read': (args) => {
      const path = args.at(-1) ?? '';
      const text = files.get(path) ?? '';
      const lineFlag = args.indexOf('--line');
      return envelope({
        checkout,
        path,
        text,
        revision,
        lines: text.split('\n').length,
        ...(lineFlag > 0 ? { targetLine: Number(args[lineFlag + 1]) } : {}),
      });
    },
    'files search': () =>
      envelope({
        checkout,
        query: 'second',
        mode: 'content',
        hits: [{ path: 'docs/guide.md', line: 2, preview: 'second line' }],
        truncated: false,
      }),
    'files create': (args) => {
      const path = args.at(-1) ?? '';
      files.set(path, '');
      return envelope({ checkout, path, revision, action: 'create', receipt: null });
    },
    'files rename': (args) => {
      const from = args.at(-2) ?? '';
      const path = args.at(-1) ?? '';
      files.set(path, files.get(from) ?? '');
      files.delete(from);
      return envelope({ checkout, from, path, revision, action: 'rename', receipt: null });
    },
    'files delete': (args) => {
      const path = args.at(-1) ?? '';
      files.delete(path);
      return envelope({ checkout, path, action: 'delete', receipt: null });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'files',
    ),
  );
  await click(
    document.querySelector<HTMLButtonElement>('[aria-label="File tree"] button') ?? undefined,
  );
  const treeRows = [
    ...document.querySelectorAll<HTMLButtonElement>(
      '[aria-label="File tree"] button[data-file-row]',
    ),
  ];
  treeRows[0]?.focus();
  await act(async () =>
    treeRows[0]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true })),
  );
  expect(document.activeElement).toBe(treeRows[1]);
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(
      (button) => button.textContent === 'Search',
    ),
  );
  await choose(document.querySelector('[aria-label="File search mode"]') ?? undefined, 'content');
  await act(async () => {
    const input = document.querySelector<HTMLInputElement>('[aria-label="Search files"]');
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(
      input,
      'second',
    );
    input?.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await click(
    document.querySelector<HTMLButtonElement>('[aria-label="Run file search"]') ?? undefined,
  );
  await click(
    document.querySelector<HTMLButtonElement>(
      '[aria-label="File search results"] button:nth-child(2)',
    ) ?? undefined,
  );
  expect((byTestId('file-editor-text')[0] as HTMLTextAreaElement).selectionStart).toBe(6);
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(
      (button) => button.textContent === 'Files',
    ),
  );
  const goTo = document.querySelector<HTMLInputElement>('[aria-label="Go to file and line"]');
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(
      goTo,
      'docs/guide.md:2',
    );
    goTo?.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () => goTo?.form?.requestSubmit());
  expect(
    calls.some(
      (args) =>
        args[1] === 'files' && args[2] === 'read' && args.includes('--line') && args.includes('2'),
    ),
  ).toBe(true);
  await click(document.querySelector<HTMLButtonElement>('[aria-label="Create file"]') ?? undefined);
  (document.querySelector('#new-file-path') as HTMLInputElement).value = 'docs/new.md';
  await click(byTestId('confirm-file-create')[0]);
  expect(files.has('docs/new.md')).toBe(true);
  await click(document.querySelector<HTMLButtonElement>('[aria-label="Rename"]') ?? undefined);
  (document.querySelector('#rename-file-path') as HTMLInputElement).value = 'docs/renamed.md';
  await click(byTestId('confirm-file-rename')[0]);
  expect(files.has('docs/renamed.md')).toBe(true);
  await click(document.querySelector<HTMLButtonElement>('[aria-label="Delete"]') ?? undefined);
  await click(
    [
      ...document.querySelectorAll<HTMLButtonElement>('[data-testid="file-delete-dialog"] button'),
    ].find((button) => button.textContent === 'Cancel'),
  );
  expect(files.has('docs/renamed.md')).toBe(true);
  await click(document.querySelector<HTMLButtonElement>('[aria-label="Delete"]') ?? undefined);
  await click(byTestId('confirm-file-delete')[0]);
  expect(files.has('docs/renamed.md')).toBe(false);
});

test('project Git actions stage, unstage and commit through the CLI bridge', async () => {
  let staged = false;
  let committed = false;
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'git status': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true },
        branch: 'main',
        changes: committed
          ? []
          : [{ path: 'note.txt', index: staged ? 'A' : '?', workingTree: staged ? ' ' : '?' }],
      }),
    'git stage': () => {
      staged = true;
      return envelope({ path: 'note.txt', action: 'stage', receipt: null });
    },
    'git unstage': () => {
      staged = false;
      return envelope({ path: 'note.txt', action: 'unstage', receipt: null });
    },
    'git commit': () => {
      committed = true;
      return envelope({ oid: 'abcdef0123456789', summary: 'Add note', receipt: null });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll('button')].find((button) => button.textContent === 'git1'),
  );
  const action = (label: string) =>
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="Git status"] button')].find(
      (button) => button.textContent === label || button.getAttribute('aria-label') === label,
    );
  await click(action('Stage note.txt'));
  expect(action('Unstage note.txt')).toBeDefined();
  await click(action('Unstage note.txt'));
  expect(action('Stage note.txt')).toBeDefined();
  await click(action('Stage note.txt'));
  const message = document.querySelector<HTMLTextAreaElement>('[aria-label="Commit message"]');
  await act(async () => {
    if (message) {
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(
        message,
        'Add note',
      );
      message.dispatchEvent(new Event('input', { bubbles: true }));
    }
  });
  expect(action(' Commit')?.disabled).toBe(false);
  await click(action(' Commit'));
  expect(document.querySelector('[aria-label="Git status"]')?.textContent).toContain(
    'Working tree clean.',
  );
  // The tab badge recounts after the commit.
  expect(
    document.querySelector('nav[aria-label="lantern-cove tabs"] button:nth-child(5)')?.textContent,
  ).toBe('git');
  expect(calls.some((args) => args.includes('commit') && args.includes('--message=Add note'))).toBe(
    true,
  );
});

test('project Git branch panel creates and confirms deletion through the CLI bridge', async () => {
  let created = false;
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'git status': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true },
        branch: 'main',
        changes: [],
      }),
    'git branches': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true },
        branches: [
          { name: 'main', oid: 'abc', current: true, checkedOutAt: '/h/src/lantern-cove' },
          ...(created ? [{ name: 'next', oid: 'abc', current: false }] : []),
        ],
      }),
    'git branch create': () => {
      created = true;
      return envelope({ name: 'next', action: 'create', receipt: null });
    },
    'git branch delete': () => {
      created = false;
      return envelope({ name: 'next', action: 'delete', receipt: null });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll('button')].find((button) => button.textContent === 'git'),
  );
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="Git status"] button')].find(
      (button) => button.textContent === 'Branches(1)',
    ),
  );
  const name = document.querySelector<HTMLInputElement>('[aria-label="New branch name"]');
  await act(async () => {
    if (name) {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(name, 'next');
      name.dispatchEvent(new Event('input', { bubbles: true }));
    }
  });
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="Local branches"] button')].find(
      (button) => button.textContent === 'Create branch',
    ),
  );
  expect(calls.some((args) => args.includes('create') && args.includes('next'))).toBe(true);
  expect(document.querySelector('[aria-label="Local branches"]')?.textContent).toContain('next');
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="Local branches"] button')].find(
      (button) => button.textContent === 'Delete',
    ),
  );
  expect(byTestId('git-delete-branch-dialog')).toHaveLength(1);
  await click(byTestId('confirm-git-delete-branch')[0]);
  expect(calls.some((args) => args.includes('delete') && args.includes('next'))).toBe(true);
});

test('project Git stash panel saves changes and confirms a drop through the CLI bridge', async () => {
  let saved = false;
  const checkout = { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'git status': () => envelope({ checkout, branch: 'main', changes: [] }),
    'git stashes': () =>
      envelope({
        checkout,
        stashes: saved ? [{ ref: 'stash@{0}', oid: 'abc', message: 'On main: saved' }] : [],
      }),
    'git stash create': () => {
      saved = true;
      return envelope({ checkout, created: true, oid: 'abc', receipt: null });
    },
    'git stash drop': () => {
      saved = false;
      return envelope({ checkout, action: 'drop', ref: 'stash@{0}', oid: 'abc', receipt: null });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll('button')].find((button) => button.textContent === 'git'),
  );
  await click(document.querySelector<HTMLButtonElement>('[aria-label="Stashes"]') ?? undefined);
  expect(document.querySelector('[aria-label="Git stashes"]')?.textContent).toContain(
    'No saved stashes.',
  );
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="Git stashes"] button')].find(
      (button) => button.textContent === 'Stash changes',
    ),
  );
  expect(document.querySelector('[aria-label="Git stashes"]')?.textContent).toContain('stash@{0}');
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="Git stashes"] button')].find(
      (button) => button.textContent === 'Drop',
    ),
  );
  expect(byTestId('git-drop-stash-dialog')).toHaveLength(1);
  await click(byTestId('confirm-git-drop-stash')[0]);
  expect(
    calls.some(
      (args) => args.includes('drop') && args.includes('stash@{0}') && args.includes('--oid=abc'),
    ),
  ).toBe(true);
  expect(document.querySelector('[aria-label="Git stashes"]')?.textContent).toContain(
    'No saved stashes.',
  );
});

test('project Git remote panel shows its upstream and confirms an explicit push', async () => {
  const checkout = { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'git status': () => envelope({ checkout, branch: 'main', changes: [] }),
    'git branches': () =>
      envelope({ checkout, branches: [{ name: 'main', oid: 'abc', current: true }] }),
    'git stashes': () => envelope({ checkout, stashes: [] }),
    'git graph': () => envelope({ checkout, rows: [], commits: 0 }),
    'git tracking': () =>
      envelope({ checkout, branch: 'main', remote: 'origin', upstream: 'main' }),
    'git push': () =>
      envelope({
        checkout,
        branch: 'main',
        remote: 'origin',
        upstream: 'main',
        action: 'push',
        before: 'abc',
        after: 'abc',
        output: '',
        receipt: null,
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll('button')].find((button) => button.textContent === 'git'),
  );
  await click(document.querySelector<HTMLButtonElement>('[aria-label="Remote"]') ?? undefined);
  expect(document.querySelector('[aria-label="Git sync"]')?.textContent).toContain(
    'main tracks origin/main',
  );
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="Git sync"] button')].find(
      (button) => button.textContent === 'Push',
    ),
  );
  expect(byTestId('git-sync-dialog')[0]?.textContent).toContain('without force');
  await click(byTestId('confirm-git-sync')[0]);
  expect(calls.some((args) => args.includes('push') && args.includes('--yes'))).toBe(true);
  expect(document.querySelectorAll('[aria-label="Git sync"]')).toHaveLength(1);
  // One side panel at a time: Stashes takes Remote's place.
  await click(document.querySelector<HTMLButtonElement>('[aria-label="Stashes"]') ?? undefined);
  expect(document.querySelectorAll('[aria-label="Git sync"]')).toHaveLength(0);
  expect(document.querySelectorAll('[aria-label="Git stashes"]')).toHaveLength(1);
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="Git status"] button')].find(
      (button) => button.textContent === 'Graph',
    ),
  );
  expect(document.querySelectorAll('[aria-label="Git graph"]')).toHaveLength(1);
  // The graph has its own branch filter; the branch list belongs to Status.
  expect(document.querySelectorAll('[aria-label="Local branches"]')).toHaveLength(0);
});

test('project Git graph filters a branch and compares a selected commit', async () => {
  const checkout = { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true };
  const feature = {
    oid: 'f'.repeat(40),
    parents: ['a'.repeat(40)],
    subject: 'Feature commit',
    author: 'Test',
    authoredAt: '2026-09-27T12:00:00Z',
    refs: ['feature'],
  };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'git status': () => envelope({ checkout, branch: 'main', changes: [] }),
    'git branches': () =>
      envelope({
        checkout,
        branches: [
          { name: 'main', oid: 'a', current: true },
          { name: 'feature', oid: feature.oid, current: false },
        ],
      }),
    'git graph': (args) =>
      envelope({
        checkout,
        branch: args.includes('--branch') ? 'feature' : undefined,
        rows: args.includes('--branch')
          ? [{ graph: '* ', commit: feature }]
          : [
              { graph: '* ', commit: feature },
              { graph: '* ', commit: { ...feature, oid: 'a'.repeat(40), subject: 'Main commit' } },
            ],
        commits: args.includes('--branch') ? 1 : 2,
      }),
    'git compare': () =>
      envelope({
        checkout,
        base: 'a'.repeat(40),
        head: feature.oid,
        behind: 1,
        ahead: 1,
        patch: '+feature\n',
        rows: [{ kind: 'change', left: '', right: 'feature' }],
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll('button')].find((button) => button.textContent === 'git'),
  );
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[aria-label="Git status"] button')].find(
      (button) => button.textContent === 'Graph',
    ),
  );
  expect(document.querySelector('[aria-label="Commits"]')?.textContent).toContain('Main commit');
  await choose(document.querySelector('[aria-label="Graph branch"]') ?? undefined, 'feature');
  expect(document.querySelector('[aria-label="Commits"]')?.textContent).not.toContain(
    'Main commit',
  );
  await click(
    document.querySelector<HTMLButtonElement>('[aria-label="Commits"] button') ?? undefined,
  );
  await click(
    document.querySelector<HTMLButtonElement>('[aria-label="Compare refs"]') ?? undefined,
  );
  const base = document.querySelector<HTMLInputElement>('[aria-label="Compare base"]');
  await act(async () => {
    if (base) {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(base, 'main');
      base.dispatchEvent(new Event('input', { bubbles: true }));
    }
  });
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'Compare',
    ),
  );
  expect(document.querySelector('[aria-label="Git comparison"]')?.textContent).toContain(
    '1 behind, 1 ahead',
  );
  expect(
    calls.some(
      (args) => args.includes('compare') && args.includes('main') && args.includes(feature.oid),
    ),
  ).toBe(true);
});

test('Sessions and Projects tabs keep the same live session and expand the goal composer in place', async () => {
  const terms = fakeTerminals();
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope([
        managedRow('aaaaaaaa', {
          lastState: {
            state: 'waiting-permission',
            confidence: 0.9,
            at: '2026-09-25T12:00:00.000Z',
            source: 'hook',
          },
        }),
        managedRow('finished', {
          lastState: {
            state: 'failed',
            confidence: 0.9,
            at: '2026-09-25T12:00:00.000Z',
            source: 'hook',
          },
        }),
        managedRow('queuedone', {
          alive: false,
          lastState: {
            state: 'queued',
            confidence: 1,
            at: '2026-09-25T12:00:00.000Z',
            source: 'mesa',
          },
        }),
      ]),
    resize: (args) => envelope({ session: args[3], target: 'x', cols: 80, rows: 24 }),
  });
  const byTestId = await renderWithMesa(<App />, bridge, fakePlatform({ terminal: terms.host }));
  const tabs = () => [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')];
  expect(
    tabs()
      .find((tab) => tab.textContent?.includes('Sessions'))
      ?.getAttribute('aria-selected'),
  ).toBe('true');
  await click(tabs().find((tab) => tab.textContent?.includes('Projects')));
  expect(byTestId('projects-screen')).toHaveLength(0);
  await click(byTestId('sidebar-project')[0]);
  expect(byTestId('project-workspace')).toHaveLength(1);
  expect(byTestId('project-active-session')).toHaveLength(2);
  expect(byTestId('project-workspace')[0]?.textContent).toContain('finished');
  expect(byTestId('project-active-session')[1]?.getAttribute('aria-label')).toContain('queuedone');
  expect(
    byTestId('project-active-session')[0]?.querySelector('[data-state="waiting-permission"]'),
  ).not.toBeNull();
  // Folded, its options are there but inert.
  expect(document.querySelector('#session-location')?.closest('[inert]')).not.toBeNull();
  await act(async () => (byTestId('project-goal')[0] as HTMLTextAreaElement).focus());
  expect(document.querySelector('#session-location')?.closest('[inert]')).toBeNull();
  await click(byTestId('project-active-session')[0]);
  expect(byTestId('terminal-aaaaaaaa')).toHaveLength(1);
  expect(
    tabs()
      .find((tab) => tab.textContent?.includes('Sessions'))
      ?.getAttribute('aria-selected'),
  ).toBe('true');
  await click(tabs().find((tab) => tab.textContent?.includes('Projects')));
  await openProject(byTestId, 1);
  expect(byTestId('project-workspace')[0]?.textContent).toContain('tide');
  await click(tabs().find((tab) => tab.textContent?.includes('Sessions')));
  // Projects goes back to the project last shown, with none picked.
  await click(tabs().find((tab) => tab.textContent?.includes('Projects')));
  expect(byTestId('selected-session')).toHaveLength(0);
  expect(byTestId('project-workspace')[0]?.textContent).toContain('tide');
});

test('Sessions selects a newly discovered managed session after initially seeing only foreign rows', async () => {
  let rows: TreeRow[] = [foreignRow];
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope(rows),
  });
  const events = fakeSessionEvents();
  const byTestId = await renderWithMesa(<App />, bridge, fakePlatform({ sessions: events.host }));
  expect(byTestId('selected-session')).toHaveLength(0);
  rows = [foreignRow, managedRow('aaaaaaaa')];
  await act(async () => events.push());
  expect(byTestId('selected-session')).toHaveLength(1);
  expect(byTestId('terminal-aaaaaaaa')).toHaveLength(1);
});

test("a session's terminal takes its project's theme override over the profile's", async () => {
  const { bridge } = fakeBridge({
    projects: () =>
      envelope(
        PROJECTS.map((row) =>
          row.name === 'lantern-cove'
            ? { ...row, overrides: { terminal: { theme: 'dark' } }, terminalTheme: 'dark' }
            : row,
        ),
      ),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
    resize: (args) => envelope({ session: args[3], target: 'x', cols: 80, rows: 24 }),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({ terminal: fakeTerminals().host }),
  );
  // The profile's theme follows the light interface; lantern-cove's mesa.yaml says dark.
  expect(byTestId('terminal-aaaaaaaa')[0]?.style.background).toBe(
    TERMINAL_PRESETS['mesa-dark'].colors.background,
  );
});

test('sidebar selects an exact session and keeps its terminal alive across navigation', async () => {
  const terms = fakeTerminals();
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope([managedRow('aaaaaaaa'), foreignRow, managedRow('bbbbbbbb', { project: 'other' })]),
    resize: (args) => envelope({ session: args[3], target: 'x', cols: 80, rows: 24 }),
  });
  const byTestId = await renderWithMesa(<App />, bridge, fakePlatform({ terminal: terms.host }));
  expect(byTestId('sidebar-session').map((item) => item.textContent)).toEqual([
    'aaaaaaaaworking, selected',
    'bbbbbbbbworking',
  ]);
  await click(byTestId('sidebar-session')[1]);
  expect(byTestId('selected-session')[0]?.textContent).toContain('bbbbbbbb');
  expect(byTestId('terminal-bbbbbbbb')).toHaveLength(1);
  expect(terms.calls.filter((call) => call[0] === 'open').map((call) => call[1])).toEqual([
    'aaaaaaaa',
    'bbbbbbbb',
  ]);
  await click(byTestId('nav-doctor')[0]);
  await click(document.querySelector<HTMLElement>('[role="tab"]') ?? byTestId('nav-sessions')[0]);
  await click(byTestId('sidebar-session')[1]);
  expect(byTestId('terminal-bbbbbbbb')).toHaveLength(1);
  expect(terms.calls.filter((call) => call[0] === 'close')).toEqual([]);
  expect(terms.calls.filter((call) => call[0] === 'open')).toHaveLength(2);
  const handle = document.querySelector('[aria-label="Resize sidebar"]') as HTMLElement;
  await press(handle, 'ArrowRight');
  expect(byTestId('workspace-sidebar')[0]?.style.width).toBe('280px');
  await click(document.querySelector('[aria-label="Collapse sidebar"]') as HTMLElement);
  expect(byTestId('workspace-sidebar')[0]?.dataset.collapsed).toBe('true');
  expect(byTestId('workspace-sidebar')[0]?.style.width).toBe('');
  expect(document.querySelector('[aria-label="Resize sidebar"]')).toBeNull();
  await click(document.querySelector('[aria-label="Expand sidebar"]') as HTMLElement);
  expect(byTestId('workspace-sidebar')[0]?.style.width).toBe('280px');
  await click(document.querySelector('[aria-label="Collapse sidebar"]') as HTMLElement);
  expect(byTestId('selected-session')).toHaveLength(1);
  await click(byTestId('search-trigger')[0]);
  const grid = byTestId('palette-query')[0] as HTMLInputElement;
  await searchFor('Open Grid View');
  await press(grid, 'Enter');
  expect(byTestId('grid-toolbar')).toHaveLength(1);
});

test('Sessions sidebar shows a branch, compact control, and child action', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope([
        managedRow('aaaaaaaa', { worktree: { path: '/h/worktrees/feature', branch: 'feature' } }),
      ]),
    open: () => envelope(managedRow('child001')),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const card = () => byTestId('sidebar-session')[0];
  expect(card()?.textContent).toContain('feature');
  expect(card()?.textContent).toContain('working');
  await click(document.querySelector('[aria-label="Compact aaaaaaaa card"]') as HTMLElement);
  expect(card()?.textContent).toBe('aaaaaaaa, selected');
  expect(byTestId('selected-session')).toHaveLength(1);
  await click(document.querySelector('[aria-label="Expand aaaaaaaa card"]') as HTMLElement);
  expect(card()?.textContent).toContain('feature');
  expect(card()?.textContent).toContain('working');
  await click(
    document.querySelector(
      '[aria-label="New child session from aaaaaaaa (aaaaaaaa)"]',
    ) as HTMLElement,
  );
  // At once, in its own worktree on a branch Mesa names.
  expect(calls).toContainEqual([
    '--json',
    'open',
    '--parent',
    'aaaaaaaa',
    '--worktree',
    '--',
    'lantern-cove',
  ]);
});

test('unnamed sessions are told apart by their goal, else their id, and idle is not warm', async () => {
  const idle = { state: 'idle' as const, confidence: 0.9, at: '2026-09-25T12:00:00.000Z' };
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope([
        managedRow('aaaaaaaa', { goal: '\n  Fix the login redirect\nthen run the tests' }),
        managedRow('bbbbbbbb', { name: 'Review', goal: 'Not shown' }),
        managedRow('cccccccc'),
        managedRow('dddddddd', { lastState: { ...idle, source: 'hook' } }),
      ]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const titles = ['Fix the login redirect', 'Review', 'cccccccc', 'dddddddd'];
  const cards = byTestId('sidebar-session');
  expect(cards.map((card) => card.querySelector('.truncate')?.textContent)).toEqual(titles);
  const icon = cards[3]?.querySelector('svg');
  expect(icon?.classList.contains('text-state-waiting')).toBe(false);
  expect(icon?.classList.contains('text-state-idle')).toBe(true);
  await click(cards[0]);
  expect(byTestId('selected-session')[0]?.textContent).toContain('Fix the login redirect');
  expect(
    document.querySelector('[aria-label="Archive Fix the login redirect (aaaaaaaa)"]'),
  ).not.toBeNull();
  await openProject(byTestId);
  expect(byTestId('project-active-session').map((card) => card.getAttribute('aria-label'))).toEqual(
    titles.map(
      (title, i) => `Open ${title} (${['aaaaaaaa', 'bbbbbbbb', 'cccccccc', 'dddddddd'][i]})`,
    ),
  );
});

test('Sessions sidebar menu opens the selected session dependency editor', async () => {
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(
    document.querySelector('[aria-label="More actions for aaaaaaaa (aaaaaaaa)"]') as HTMLElement,
  );
  const options = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
  expect(options.map((item) => item.textContent)).toEqual([
    'New terminal session',
    'New child worktree session',
    'Set dependency',
    'Mark as unread',
  ]);
  await click(options[2]);
  expect(byTestId('dependency-dialog')[0]?.textContent).toContain('Set dependency for aaaaaaaa');
});

test('General session menu can start a child terminal without a project', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa', { project: GENERAL_PROJECT })]),
    open: () => envelope(managedRow('child001', { project: GENERAL_PROJECT })),
  });
  await renderWithMesa(<App />, bridge);
  await click(
    document.querySelector('[aria-label="More actions for aaaaaaaa (aaaaaaaa)"]') as HTMLElement,
  );
  const options = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
  expect(options.map((item) => item.textContent)).toEqual([
    'New terminal session',
    'Set dependency',
    'Mark as unread',
  ]);
  await click(options[0]);
  expect(calls).toContainEqual([
    '--json',
    'open',
    '--parent',
    'aaaaaaaa',
    '--terminal',
    '--general',
    '--',
  ]);
});

test('selected session details read native context by exact id and keep unknown facts honest', async () => {
  const row = managedRow('aaaaaaaa', { attention: 0.83 });
  let reading = true;
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([row]),
    show: () =>
      envelope(
        reading
          ? {
              ...row,
              instructions: { state: 'configured', reason: 'SessionStart hook is configured' },
              vault: { state: 'configured', reason: 'mesa-vault is mounted in its launch command' },
              context: {
                used: 57.56,
                window: 258400,
                at: '2026-09-27T12:01:00.000Z',
                source: 'transcript',
                model: 'claude-opus-5-5',
                effort: 'xhigh',
              },
            }
          : {
              ...row,
              instructions: { state: 'missing', reason: 'Run mesa hooks install' },
              vault: { state: 'unsupported', reason: 'A plain terminal runs no agent' },
            },
      ),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(document.querySelector('[aria-label="Session details"]') as HTMLElement);
  const details = byTestId('selected-session-details')[0];
  expect(calls).toContainEqual(['--json', 'show', '--full', '--', 'aaaaaaaa']);
  expect(details?.textContent).toContain('/src/lantern-cove');
  expect(details?.textContent).toContain('Modelclaude-opus-5-5');
  expect(details?.textContent).toContain('Effortxhigh');
  expect(details?.textContent).toContain('Confidence95%');
  expect(details?.textContent).toContain('Attention0.83');
  expect(details?.textContent).toContain('Instructionsconfigured: SessionStart hook is configured');
  expect(details?.textContent).toContain(
    'Vaultconfigured: mesa-vault is mounted in its launch command',
  );
  expect(details?.textContent).toContain('58% of 258,400 tokens');
  expect(details?.textContent).toContain('transcript');
  const ring = document.querySelector<HTMLElement>('[aria-label="Context window: 58%"]');
  expect(ring?.tagName).toBe('BUTTON');
  // The Board's context bar tones: amber from 55%.
  expect(ring?.getAttribute('data-tone')).toBe('amber');
  reading = false;
  await click(document.querySelector('[aria-label="Session details"]') as HTMLElement);
  await click(document.querySelector('[aria-label="Session details"]') as HTMLElement);
  expect(details?.textContent).toContain('ContextUnknown');
  expect(details?.textContent).toContain('ModelUnknown');
  expect(details?.textContent).toContain('EffortUnknown');
  expect(details?.textContent).toContain('Instructionsmissing: Run mesa hooks install');
  expect(details?.textContent).toContain('Vaultunsupported: A plain terminal runs no agent');
  const unknown = document.querySelector<HTMLElement>('[aria-label="Context window: unknown"]');
  expect(unknown?.tagName).toBe('BUTTON');
  await click(unknown ?? undefined);
  expect(document.querySelector('[data-testid="context-panel"]')?.textContent).toContain(
    "No context reading yet: one appears after the agent's first reply.",
  );
});

test('selected session details list the mesa commands an agent session runs unasked', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa', { agent: 'codex' })]),
    show: () =>
      envelope({
        ...managedRow('aaaaaaaa', { agent: 'codex' }),
        instructions: { state: 'configured', reason: 'SessionStart hook is configured' },
        vault: {
          state: 'configured',
          reason: 'The mesa vault commands, through the mesa-vault skill',
        },
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(document.querySelector('[aria-label="Session details"]') as HTMLElement);
  const commands = byTestId('session-mesa-commands')[0];
  const listed = [...(commands?.querySelectorAll('li') ?? [])].map((item) => item.textContent);
  expect(listed).toContain('mesa vault search');
  expect(listed).toContain('mesa decisions evaluate');
  // No server to ask (ADR-0031).
  expect(calls.filter((argv) => argv[1] === 'vault' && argv[2] === 'mcp')).toEqual([]);
  // Its decision assistance is read beside them (DecisionAssistancePanel).
  expect(calls).toContainEqual(['--json', 'decisions', 'status', '--session', 'aaaaaaaa']);
  expect(byTestId('session-decisions')[0]?.textContent).toContain('Off: no Decision model');
  // With no model, Set up opens Settings on Smarter decisions.
  await click(
    [...(byTestId('session-decisions')[0]?.querySelectorAll('button') ?? [])].find(
      (b) => b.textContent === 'Set up',
    ),
  );
  expect(
    document.querySelector('[aria-label="Settings categories"] [aria-current="page"]')?.textContent,
  ).toBe('Smarter decisions');
});

test('selected session details say a plain terminal runs no mesa commands', async () => {
  const row = managedRow('aaaaaaaa', { agent: 'terminal' });
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([row]),
    show: () =>
      envelope({
        ...row,
        instructions: { state: 'unsupported', reason: 'A plain terminal' },
        vault: { state: 'unsupported', reason: 'A plain terminal runs no agent' },
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(document.querySelector('[aria-label="Session details"]') as HTMLElement);
  expect(byTestId('session-mesa-commands')[0]?.textContent).toBe(
    'None: a plain terminal runs no agent',
  );
  // The vault status sits beside the commands.
  expect(byTestId('selected-session-details')[0]?.textContent).toContain(
    'Vaultunsupported: A plain terminal runs no agent',
  );
  expect(calls.filter((argv) => argv[1] === 'vault' && argv[2] === 'mcp')).toEqual([]);
  // Nor any decision assistance: there is no agent to advise.
  expect(byTestId('selected-session-details')[0]?.textContent).toContain(
    'DecisionsNone: a plain terminal runs no agent',
  );
  expect(calls.filter((argv) => argv[1] === 'decisions')).toEqual([]);
});

test("a selected session's context ring stops at 100% and turns red, as the Board's bar does", async () => {
  const context = {
    used: 120.4,
    window: 200000,
    at: '2026-09-27T12:01:00.000Z',
    source: 'transcript' as const,
  };
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa', { context })]),
  });
  await renderWithMesa(<App />, bridge);
  const ring = document.querySelector<HTMLElement>('[aria-label="Context window: 100%"]');
  expect(ring?.getAttribute('data-tone')).toBe('red');
  // Clicking the ring opens its context use.
  await click(ring ?? undefined);
  const panel = document.querySelector('[data-testid="context-panel"]')?.textContent;
  expect(panel).toContain('100% used');
  expect(panel).toMatch(/of [\d,]+ tokens/);
  expect(panel).toContain('Model');
});

test('selected-session image preview can be removed or sent only to the selected Claude session', async () => {
  const path = '/tmp/invented.png';
  const image = {
    profile: 'default',
    session: 'aaaaaaaa',
    path,
    name: 'invented.png',
    mime: 'image/png',
    bytes: 68,
    revision: 'a'.repeat(64),
    dataUrl: 'data:image/png;base64,iVBORw0KGgo=',
  };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa'), managedRow('bbbbbbbb')]),
    'image preview': () => envelope(image),
    'image send': () => envelope({ sent: true, session: 'aaaaaaaa', chars: 90 }),
  });
  const byTestId = await renderWithMesa(<App />, bridge, fakePlatform({ file: path }));
  await click(document.querySelector('[aria-label="Attach image"]') as HTMLElement);
  expect(calls).toContainEqual(['--json', 'image', 'preview', '--', 'aaaaaaaa', path]);
  expect(document.querySelector('img[alt="Selected image: invented.png"]')).not.toBeNull();
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'Remove image',
    ),
  );
  expect(document.querySelector('img[alt="Selected image: invented.png"]')).toBeNull();
  expect(calls.some((args) => args[1] === 'image' && args[2] === 'send')).toBe(false);

  await click(document.querySelector('[aria-label="Attach image"]') as HTMLElement);
  await click(byTestId('sidebar-session')[1]);
  expect(document.querySelector('img[alt="Selected image: invented.png"]')).toBeNull();
  await click(byTestId('sidebar-session')[0]);
  await click(document.querySelector('[aria-label="Attach image"]') as HTMLElement);
  const form = document.querySelector('[aria-label="Prompt for aaaaaaaa"]')?.closest('form');
  expect(form).not.toBeNull();
  await act(async () => form?.requestSubmit());
  expect(calls).toContainEqual([
    '--json',
    'image',
    'send',
    '--no-from',
    '--revision',
    image.revision,
    '--profile',
    'default',
    '--',
    'aaaaaaaa',
    path,
  ]);
  expect(document.querySelector('img[alt="Selected image: invented.png"]')).toBeNull();
});

test('selected session reviews an exact native response passage beside its running terminal', async () => {
  const row = nativeResponse('A violet otter.', 'a');
  const preview = {
    id: 'c'.repeat(64),
    target: 'aaaaaaaa',
    source: row.source,
    revision: row.revision,
    passage: 'violet otter',
    comment: 'Check this claim.',
    prompt: 'Review this exact passage',
  };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
    'review responses': () => envelope({ rows: [row], reviews: [], truncated: false }),
    'review preview': () => envelope(preview),
    'review send': () => envelope({ id: preview.id, target: 'aaaaaaaa', status: 'delivered' }),
  });
  const platform = fakePlatform();
  const byTestId = await renderWithMesa(<App />, bridge, platform);
  const review = await openReplies();
  expect(byTestId('terminal-panel')).toHaveLength(1);
  expect(review.textContent).toContain('A violet otter.');
  await click(review.querySelector('[aria-label="Copy reply"]') as HTMLElement);
  expect(platform.pasteboard).toEqual(['A violet otter.']);
  await click(
    [...review.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'A violet otter.',
    ),
  );
  expect(review.querySelector('#review-response-text')).toBeNull();
  await click(
    [...review.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent?.trim() === 'Comment',
    ),
  );
  const passage = review.querySelector('#review-response-text') as HTMLTextAreaElement;
  await act(async () => {
    passage.focus();
    passage.setSelectionRange(2, 14);
    passage.dispatchEvent(new KeyboardEvent('keyup', { bubbles: true, key: 'ArrowRight' }));
  });
  const comment = review.querySelector('#review-comment') as HTMLTextAreaElement;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(
      comment,
      'Check this claim.',
    );
    comment.dispatchEvent(new Event('input', { bubbles: true }));
  });
  expect(review.textContent).toContain('Selected characters: 12');
  expect(comment.value).toBe('Check this claim.');
  const previewButton = [...review.querySelectorAll<HTMLButtonElement>('button')].find(
    (button) => button.textContent === 'Preview review',
  );
  expect(previewButton?.disabled).toBe(false);
  await click(previewButton);
  expect(byTestId('response-review-preview')[0]?.textContent).toContain(preview.prompt);
  await click(
    [...review.querySelectorAll<HTMLButtonElement>('button')].find((button) =>
      button.textContent?.includes('Send review'),
    ),
  );
  expect(
    calls.some(
      (args) =>
        args[1] === 'review' &&
        args[2] === 'send' &&
        args.includes('--selection-profile') &&
        args.includes('aaaaaaaa'),
    ),
  ).toBe(true);
  expect(byTestId('response-review-preview')[0]?.textContent).toContain('Delivered');
});

test('a reply shows its first two lines and its blocks, each copied on its own, and opens in place, staying open when pressed again', async () => {
  const rows = [
    nativeResponse('First line.\nSecond line.\nThird line.', 'a', {
      blocks: ['Hi team,\nthe lantern ships.', 'pnpm verify'],
    }),
    nativeResponse('Older.', 'c'),
  ];
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
    'review responses': () => envelope({ rows, reviews: [], truncated: false }),
  });
  const platform = fakePlatform();
  await renderWithMesa(<App />, bridge, platform);
  const review = await openReplies();
  const heads = () => [...review.querySelectorAll<HTMLButtonElement>('button[aria-expanded]')];
  expect(heads().map((head) => head.textContent)).toEqual(['First line.\nSecond line.', 'Older.']);
  expect([...review.querySelectorAll('pre')].map((block) => block.textContent)).toEqual([
    'Hi team,\nthe lantern ships.',
    'pnpm verify',
  ]);
  await click(review.querySelector('[aria-label="Copy block 2"]') as HTMLElement);
  await click(review.querySelector('[aria-label="Copy block 1"]') as HTMLElement);
  expect(platform.pasteboard).toEqual(['pnpm verify', 'Hi team,\nthe lantern ships.']);
  const comments = () =>
    [...review.querySelectorAll<HTMLButtonElement>('button')].filter(
      (button) => button.textContent?.trim() === 'Comment',
    );
  const openRow = () => comments()[0]?.closest('div.border');
  await click(heads()[1]);
  expect(heads().map((head) => head.getAttribute('aria-expanded'))).toEqual(['false', 'true']);
  expect(openRow()?.contains(heads()[1] ?? null)).toBe(true);
  await click(heads()[1]);
  expect(heads()[1]?.getAttribute('aria-expanded')).toBe('true');
  await click(heads()[0]);
  expect(openRow()?.contains(heads()[0] ?? null)).toBe(true);
  expect(comments()).toHaveLength(1);
});

test('selected session reviews a Git hunk beside its running terminal', async () => {
  const change = {
    profile: 'default',
    session: 'aaaaaaaa',
    project: 'lantern-cove',
    checkout: '/tmp/lantern-cove',
    path: 'review.txt',
    staged: false,
    base: 'a'.repeat(40),
    source: 'b'.repeat(64),
    revision: 'c'.repeat(64),
    hunks: [{ index: 0, header: '@@ -1 +1 @@', text: '@@ -1 +1 @@\n-before\n+after\n' }],
  };
  const preview = {
    id: 'd'.repeat(64),
    target: 'aaaaaaaa',
    source: change.source,
    revision: change.revision,
    passage: change.hunks[0]?.text,
    comment: 'Please check this edit.',
    prompt: 'Review this exact Git hunk',
    path: change.path,
    base: change.base,
    staged: false,
  };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
    'review responses': () => envelope({ rows: [], reviews: [], truncated: false }),
    'git status': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true },
        branch: 'main',
        changes: [{ path: 'review.txt', index: ' ', workingTree: 'M' }],
      }),
    'review changes': () => envelope(change),
    'review change-preview': () => envelope(preview),
    'review change-send': () =>
      envelope({ id: preview.id, target: 'aaaaaaaa', status: 'delivered' }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const review = await openReplies();
  await click(
    [...review.querySelectorAll('button')].find((button) => button.textContent === 'Changes'),
  );
  await click(
    [...review.querySelectorAll('button')].find((button) => button.textContent === 'review.txt'),
  );
  await click(
    [...review.querySelectorAll('button')].find((button) => button.textContent === '@@ -1 +1 @@'),
  );
  const comment = review.querySelector('#change-review-comment') as HTMLTextAreaElement;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(
      comment,
      'Please check this edit.',
    );
    comment.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await click(
    [...review.querySelectorAll('button')].find(
      (button) => button.textContent === 'Preview review',
    ),
  );
  expect(byTestId('change-review-preview')[0]?.textContent).toContain(preview.prompt);
  await click(
    [...review.querySelectorAll('button')].find((button) =>
      button.textContent?.includes('Send review'),
    ),
  );
  expect(
    calls.some(
      (args) => args[1] === 'review' && args[2] === 'change-send' && args.includes('aaaaaaaa'),
    ),
  ).toBe(true);
  expect(byTestId('terminal-panel')).toHaveLength(1);
});

test('switching sessions while the image picker is open discards the old selection', async () => {
  let chooseFile!: (path: string) => void;
  const file = new Promise<string>((resolve) => {
    chooseFile = resolve;
  });
  const path = '/tmp/old-session.png';
  const platform = { ...fakePlatform(), pickFile: () => file };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa'), managedRow('bbbbbbbb')]),
  });
  const byTestId = await renderWithMesa(<App />, bridge, platform);
  await click(document.querySelector('[aria-label="Attach image"]') as HTMLElement);
  await click(byTestId('sidebar-session')[1]);
  await act(async () => chooseFile(path));
  await click(byTestId('sidebar-session')[0]);
  expect(calls.some((args) => args[1] === 'image')).toBe(false);
  expect(document.querySelector('img[alt="Selected image: old-session.png"]')).toBeNull();
});

test('session close opens archive confirmation and archives only after confirmation', async () => {
  let archived = false;
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope(
        archived ? [managedRow('bbbbbbbb')] : [managedRow('aaaaaaaa'), managedRow('bbbbbbbb')],
      ),
    archive: () => {
      archived = true;
      return envelope({ ...managedRow('aaaaaaaa'), archivedAt: '2026-09-27T12:00:00.000Z' });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const close = () =>
    document.querySelector('[aria-label="Archive aaaaaaaa (aaaaaaaa)"]') as HTMLElement;
  await click(close());
  expect(byTestId('archive-dialog')[0]?.textContent).toContain('Archive this session?');
  expect(calls.some((args) => args.includes('archive'))).toBe(false);
  await click(
    [...(byTestId('archive-dialog')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent === 'Cancel',
    ),
  );
  expect(byTestId('archive-dialog')).toHaveLength(0);
  await click(close());
  await click(byTestId('archive-confirm')[0]);
  expect(calls).toContainEqual(['--json', 'archive', '--', 'aaaaaaaa']);
  expect(byTestId('archive-dialog')).toHaveLength(0);
  expect(byTestId('sidebar-session')).toHaveLength(1);
  expect(byTestId('terminal-bbbbbbbb')).toHaveLength(1);
});

test('Sessions offers restore or dismiss for saved runs whose terminal ended', async () => {
  const ended = (id: string, extra: Partial<ReturnType<typeof managedRow>> = {}) =>
    managedRow(id, {
      ...extra,
      alive: false,
      lastState: {
        state: 'done',
        confidence: 1,
        at: '2026-09-27T12:00:00.000Z',
        source: 'tmux',
      },
    });
  let restored = false;
  let dismissed = false;
  const next = managedRow('cccccccc', { resumedFrom: 'aaaaaaaa' });
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope([
        ...(restored ? [next] : [ended('aaaaaaaa')]),
        ...(dismissed
          ? []
          : [
              ended('bbbbbbbb', { kind: 'terminal', agent: 'terminal', agentSessionId: undefined }),
            ]),
        ended('dddddddd', { background: true, backgroundId: 'native-background' }),
      ]),
    resume: () => {
      restored = true;
      return envelope(next);
    },
    archive: () => {
      dismissed = true;
      return envelope({ ...ended('bbbbbbbb'), archivedAt: '2026-09-27T12:01:00.000Z' });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(byTestId('recoverable-sessions')[0]?.textContent).toContain('aaaaaaaa');
  expect(
    byTestId('recoverable-sessions')[0]?.querySelectorAll('[data-testid="sidebar-session"]'),
  ).toHaveLength(2);
  expect(byTestId('session-recovery')[0]?.textContent).toContain('Restore');
  await click(
    [...(byTestId('session-recovery')[0]?.querySelectorAll('button') ?? [])].find((button) =>
      button.textContent?.includes('Restore'),
    ),
  );
  expect(calls).toContainEqual(['--json', 'resume', '--', 'aaaaaaaa']);
  expect(byTestId('terminal-cccccccc')).toHaveLength(1);
  await click(
    byTestId('recoverable-sessions')[0]?.querySelector<HTMLElement>(
      '[data-testid="sidebar-session"]',
    ) ?? undefined,
  );
  expect(byTestId('session-recovery')[0]?.textContent).not.toContain('Restore');
  await click(
    [...(byTestId('session-recovery')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent === 'Dismiss',
    ),
  );
  expect(byTestId('archive-dialog')[0]?.textContent).toContain('Its record and logs stay');
  expect(calls).not.toContainEqual(['--json', 'archive', '--', 'bbbbbbbb']);
  await click(byTestId('archive-confirm')[0]);
  expect(calls).toContainEqual(['--json', 'archive', '--', 'bbbbbbbb']);
  expect(byTestId('recoverable-sessions')).toHaveLength(0);
});

test('launch restores the sessions a restart ended; Restore all brings back the rest', async () => {
  const item = (id: string) => ({ id, ok: true, result: managedRow(`${id}-next`) });
  let back = false;
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope([
        ...(back ? [managedRow('aaaaaaaa-next', { goal: 'Oil the hinges' })] : []),
        managedRow('aaaaaaaa', {
          alive: false,
          lastState: {
            state: 'done',
            confidence: 1,
            at: '2026-09-27T12:00:00.000Z',
            source: 'tmux',
          },
        }),
      ]),
    'resume --all': (args) => {
      back = !args.includes('--interrupted');
      return envelope({
        items: args.includes('--interrupted')
          ? [item('bbbbbbbb'), item('cccccccc')]
          : [
              item('aaaaaaaa'),
              {
                id: 'dddddddd',
                ok: false,
                error: { code: 'not_found', message: 'its folder is gone' },
              },
            ],
      });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(calls).toContainEqual(['--json', 'resume', '--all', '--interrupted']);
  expect(toastTexts(byTestId)).toContain('Restored 2 sessions');

  await click(
    [...(byTestId('recoverable-sessions')[0]?.querySelectorAll('button') ?? [])].find((button) =>
      button.textContent?.includes('Restore all'),
    ),
  );
  expect(calls).toContainEqual(['--json', 'resume', '--all']);
  expect(toasts(byTestId)).toContainEqual(['alert', 'Restored 1 session\nits folder is gone']);
  // The pane showed the ended one, and goes on with the session it came back as.
  expect(document.querySelector('main')?.textContent).toContain('Oil the hinges');
});

test('Recoverable says Restoring while the launch restore runs, and offers Restore all after', async () => {
  let finish: (value: unknown) => void = () => {};
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope([
        managedRow('aaaaaaaa', {
          alive: false,
          lastState: {
            state: 'done',
            confidence: 1,
            at: '2026-09-27T12:00:00.000Z',
            source: 'tmux',
          },
        }),
      ]),
    'resume --all': () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const button = () => byTestId('recoverable-sessions')[0]?.querySelector('button') ?? undefined;
  expect(button()?.textContent).toBe('Restoring...');
  expect(button()?.disabled).toBe(true);
  await act(async () => finish(envelope({ items: [] })));
  expect(button()?.textContent).toBe('Restore all');
  expect(button()?.disabled).toBe(false);
});

test('project Overview starts worktree goals and quick empty sessions through mesa open', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    open: () => envelope(managedRow('newnewnew')),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  const form = byTestId('project-session-form')[0] as HTMLFormElement;
  await act(async () => (byTestId('project-goal')[0] as HTMLTextAreaElement).focus());
  const agent = [...form.querySelectorAll<HTMLButtonElement>('[role="radio"]')];
  await click(agent[1]);
  (byTestId('project-goal')[0] as HTMLTextAreaElement).value = 'Review the API\nThen test it';
  await choose(form.querySelector('#session-location') as HTMLElement, 'worktree');
  (byTestId('project-branch')[0] as HTMLInputElement).value = 'feature/api';
  await act(async () => form.requestSubmit());
  expect(calls).toContainEqual([
    '--json',
    'open',
    '--no-parent',
    '--agent',
    'codex',
    '--goal=Review the API\nThen test it',
    '--branch=feature/api',
    '--',
    'lantern-cove',
  ]);
  await openProject(byTestId);
  await click(byTestId('quick-main')[0]);
  expect(calls).toContainEqual(['--json', 'open', '--no-parent', '--', 'lantern-cove']);
});

test('project composer passes Plan only for a provider with a native startup mode', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    open: () => envelope(managedRow('newnewnew')),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  const form = byTestId('project-session-form')[0] as HTMLFormElement;
  await act(async () => (byTestId('project-goal')[0] as HTMLTextAreaElement).focus());
  await choose(byTestId('session-mode')[0], 'plan');
  await click(byTestId('session-background')[0]);
  await act(async () => form.requestSubmit());
  expect(calls.filter((args) => args.includes('open')).at(-1)).toEqual([
    '--json',
    'open',
    '--no-parent',
    '--agent',
    'claude',
    '--mode',
    'plan',
    '--background',
    '--',
    'lantern-cove',
  ]);
  const agents = [...form.querySelectorAll<HTMLButtonElement>('[role="radio"]')];
  await click(agents[1]);
  expect(byTestId('session-mode')).toHaveLength(0);
});

test('quick terminal tile opens a plain terminal in the selected project', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    open: () => envelope(managedRow('term0001', { kind: 'terminal', agent: 'terminal' })),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  await click(byTestId('quick-terminal')[0]);
  expect(calls).toContainEqual([
    '--json',
    'open',
    '--no-parent',
    '--terminal',
    '--',
    'lantern-cove',
  ]);
});

test('a plain terminal opens in Sessions without coding-agent send or handoff controls', async () => {
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('term0001', { kind: 'terminal', agent: 'terminal' })]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(byTestId('terminal-term0001')).toHaveLength(1);
  await sessionAction();
  expect(menuItems().map((item) => item.textContent)).not.toContain('Send a message');
  expect(document.querySelector('[aria-label="Prompt for term0001"]')).toBeNull();
  await click(document.querySelector<HTMLElement>('[role="tab"]') ?? byTestId('nav-sessions')[0]);
  expect(byTestId('session-send')).toHaveLength(0);
  expect(byTestId('session-handoff')).toHaveLength(0);
});

test('project session menu offers three real launch paths and closes after choosing one', async () => {
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    open: () => envelope(managedRow('term0001', { kind: 'terminal', agent: 'terminal' })),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const menu = document.querySelector('[aria-label="New session in lantern-cove"]') as HTMLElement;
  await click(menu);
  const options = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
  expect(options.map((button) => button.textContent)).toEqual([
    'New session',
    'New terminal session',
    'New worktree session',
  ]);
  await click(options[1]);
  expect(menu.getAttribute('aria-expanded')).toBe('false');
  expect(calls).toContainEqual([
    '--json',
    'open',
    '--no-parent',
    '--terminal',
    '--',
    'lantern-cove',
  ]);
  expect(byTestId('selected-session')).toHaveLength(1);
});

test('global New session offers General without a registered project', async () => {
  const generalRow = managedRow('gener001', { project: '__mesa_general__', cwd: '/h' });
  const { bridge, calls } = fakeBridge({
    projects: () => envelope([]),
    config: () => envelope({ defaultAgent: 'codex', shortcuts: DEFAULT_SHORTCUTS }),
    sessions: () => envelope([generalRow]),
    open: () =>
      envelope({
        ...generalRow,
        warning:
          "Review and trust Mesa's hooks in Codex; this session starts without the Mesa pointer",
      }),
    archive: () => envelope({ ...generalRow, archivedAt: '2026-09-27T12:00:00.000Z' }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const menu = document.querySelector('[aria-label="New session"]') as HTMLElement;
  await click(menu);
  const general = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((button) =>
    button.textContent?.includes('General Session'),
  );
  await click(general);
  expect(toasts(byTestId)).toContainEqual([
    'alert',
    "Review and trust Mesa's hooks in Codex; this session starts without the Mesa pointer",
  ]);
  // No --agent: mesa open takes the profile default (codex here) itself.
  expect(calls).toContainEqual(['--json', 'open', '--no-parent', '--general', '--']);
  await click(
    [...(byTestId('selected-session')[0]?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent === 'General',
    ),
  );
  expect(byTestId('selected-session')).toHaveLength(0);
  expect(byTestId('project-workspace')).toHaveLength(0);
  await click(byTestId('sidebar-session')[0]);
  await click(document.querySelector('[aria-label="Archive gener001 (gener001)"]') as HTMLElement);
  await click(byTestId('archive-confirm')[0]);
  expect(byTestId('selected-session')).toHaveLength(0);
  expect(byTestId('project-workspace')).toHaveLength(0);
});

test('selected session actions launch a child terminal and a worker with its task', async () => {
  const parent = managedRow('parent01', {
    worktree: { path: '/h/worktrees/feature', branch: 'feature' },
  });
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([parent]),
    open: () => envelope(managedRow('child001', { kind: 'terminal', agent: 'terminal' })),
    worker: () => envelope(managedRow('child002', { parent: 'parent01' })),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await sessionAction('New terminal here');
  expect(calls).toContainEqual([
    '--json',
    'open',
    '--parent',
    parent.id,
    '--terminal',
    '--',
    'lantern-cove',
  ]);

  await click(byTestId('sidebar-session')[0]);
  await sessionAction();
  const childStart = menuItems().find((item) => item.textContent === 'New worker');
  expect(childStart?.title).toBe('Its news comes back to this session as child reports');
  await click(childStart);
  const dialog = byTestId('worker-dialog')[0];
  expect(dialog?.textContent).toContain('Task');
  expect(dialog?.textContent).toContain('Its news comes back to this session as child reports.');
  await fill('worker-task', 'Parse the tide tables');
  await click(byTestId('worker-submit')[0]);
  expect(calls).toContainEqual([
    '--json',
    'worker',
    '--full',
    '--parent',
    parent.id,
    '--',
    'lantern-cove',
    'Parse the tide tables',
  ]);
});

test('selected session can fork its native conversation in place or into a worktree', async () => {
  const source = managedRow('parent01');
  const rows = [source];
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope(rows),
    fork: () => {
      const created = managedRow('fork0001', { parent: source.id });
      rows.push(created);
      return envelope(created);
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await sessionAction('Fork');
  expect(calls).toContainEqual(['--json', 'fork', '--', source.id]);
  await click(byTestId('sidebar-session')[0]);
  await sessionAction('Fork into a new branch');
  expect(byTestId('fork-dialog')).toHaveLength(1);
  (byTestId('fork-branch')[0] as HTMLInputElement).value = 'try/fork';
  await click(byTestId('fork-submit')[0]);
  expect(calls).toContainEqual(['--json', 'fork', '--branch=try/fork', '--', source.id]);
});

test('a session across several projects offers only a fork into worktrees', async () => {
  const worktree = { path: '/wt/tide-pool/shared', branch: 'shared' };
  const source = managedRow('parent01', {
    worktree: { path: '/wt/lantern-cove/shared', branch: 'shared' },
    additional: [{ project: 'tide-pool', worktree }],
  });
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([source]),
  });
  await renderWithMesa(<App />, bridge);
  await sessionAction();
  const labels = menuItems().map((item) => item.textContent);
  expect(labels.filter((label) => label?.includes('Fork'))).toEqual(['Fork into a new branch']);
});

test('project controls update profile presentation and leave the slug available when hidden', async () => {
  let rows = PROJECTS.map((row) => ({ ...row }));
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(rows),
    'projects update': (args) => {
      const name = args.at(-1);
      rows = rows.map((row) =>
        row.name === name
          ? {
              ...row,
              label: args.find((arg) => arg.startsWith('--label='))?.slice(8) ?? row.label,
              pinned: args.includes('--pinned') ? args.includes('true') : row.pinned,
              hidden: args.includes('--hidden') ? args.includes('true') : row.hidden,
            }
          : row,
      );
      return envelope({ name, path: rows[0]?.path });
    },
    unregister: () => {
      rows = rows.filter((row) => row.name !== 'lantern-cove');
      return envelope({ name: 'lantern-cove', path: '/src/lantern-cove' });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  const action = (label: string) =>
    [...(byTestId('project-menu')[0]?.parentElement?.querySelectorAll('button') ?? [])].find(
      (button) => button.textContent?.includes(label),
    );
  await click(action('Rename display label'));
  (document.querySelector('#project-label') as HTMLInputElement).value = 'Lantern Cove';
  await click(byTestId('save-project-label')[0]);
  expect(byTestId('project-workspace')[0]?.textContent).toContain('Lantern Cove');
  expect(byTestId('project-workspace')[0]?.textContent).toContain(
    'lantern-cove · /src/lantern-cove',
  );
  await click(action('Pin project'));
  expect(calls).toContainEqual([
    '--json',
    'projects',
    'update',
    '--pinned',
    'true',
    '--',
    'lantern-cove',
  ]);
  await click(action('Hide project'));
  expect(byTestId('sidebar-project').map((element) => element.textContent)).toEqual(['tide']);
  expect(byTestId('project-workspace')).toHaveLength(1);
  expect(byTestId('projects-screen')).toHaveLength(0);
  await click(action('Unregister project'));
  expect(byTestId('project-unregister-dialog')).toHaveLength(1);
  await click(byTestId('confirm-unregister-project')[0]);
  expect(calls).toContainEqual(['--json', 'unregister', '--', 'lantern-cove']);
  // Hidden, it had no place in the list: the first listed project shows instead.
  expect(byTestId('project-workspace')[0]?.textContent).toContain('tide');
});

test('a sidebar project right-click offers the project actions, and unregistering the one in view shows the next', async () => {
  const harbor = {
    ...(PROJECTS[1] as ProjectRow),
    name: 'harbor',
    label: 'harbor',
    path: '/src/harbor',
  };
  let rows: ProjectRow[] = [...PROJECTS, harbor];
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(rows),
    'projects update': () => envelope({ name: 'lantern-cove', path: '/src/lantern-cove' }),
    unregister: (args) => {
      const removed = rows.find((row) => row.name === args.at(-1));
      rows = rows.filter((row) => row !== removed);
      return envelope({ name: removed?.name, path: removed?.path });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId, 1);
  const rightClick = (index: number) =>
    act(async () => {
      byTestId('sidebar-project')[index]?.dispatchEvent(
        new MouseEvent('contextmenu', {
          bubbles: true,
          cancelable: true,
          clientX: 40,
          clientY: 80,
        }),
      );
    });
  const menuItems = () => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
  await rightClick(0);
  await click(menuItems().find((item) => item.textContent === 'Pin project'));
  expect(calls).toContainEqual([
    '--json',
    'projects',
    'update',
    '--pinned',
    'true',
    '--',
    'lantern-cove',
  ]);
  await rightClick(1);
  const items = menuItems();
  const buttons = byTestId('project-menu')[0]?.parentElement?.querySelectorAll('button') ?? [];
  expect(items.map((item) => item.textContent)).toEqual(
    [...buttons].map((button) => button.textContent),
  );
  expect(items.map((item) => item.textContent)).toEqual([
    'Rename display label',
    'Pin project',
    'Hide project',
    'Move up',
    'Move down',
    'Move to another profile',
    'Unregister project',
  ]);
  await click(items.at(-1));
  await click(byTestId('confirm-unregister-project')[0]);
  expect(calls).toContainEqual(['--json', 'unregister', '--', 'tide']);
  expect(byTestId('project-workspace')[0]?.textContent).toContain('harbor');
  expect(byTestId('sidebar-project').map((element) => element.textContent)).toEqual([
    'lantern-cove',
    'harbor',
  ]);
});

test('Search Mesa opens with Cmd+K, filters destinations, and navigates with Enter', async () => {
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await act(async () => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', metaKey: true, bubbles: true }));
  });
  expect(byTestId('command-palette')).toHaveLength(1);
  const input = byTestId('palette-query')[0] as HTMLInputElement;
  await searchFor('lantern');
  expect(byTestId('palette-hit').map((hit) => hit.dataset.value)).toEqual([
    'project:lantern-cove',
    'session:aaaaaaaa',
    'impact:project:lantern-cove',
    'vault:lantern',
  ]);
  await press(input, 'Enter');
  expect(byTestId('project-workspace')).toHaveLength(1);
  await click(byTestId('search-trigger')[0]);
  const again = byTestId('palette-query')[0] as HTMLInputElement;
  await searchFor('lantern');
  await press(again, 'ArrowDown');
  await press(again, 'Enter');
  expect(byTestId('selected-session')).toHaveLength(1);
});

test('Search Mesa offers Search vault for typed text, which opens the Vault screen searching it', async () => {
  const note = {
    path: 'wiki/tide.md',
    kind: 'markdown',
    category: 'wiki',
    size: 10,
    modified: '2026-09-24T12:00:00.000Z',
  };
  const { bridge, calls } = fakeBridge({
    'vault list': () => envelope({ vault: '/h/vault', total: 1, items: [note] }),
    'vault search': () => envelope({ total: 0, truncated: false, items: [] }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('search-trigger')[0]);
  const input = byTestId('palette-query')[0] as HTMLInputElement;
  await searchFor('harbour lights');
  // Nothing else matches, so Enter chooses it.
  expect(byTestId('palette-empty')).toHaveLength(1);
  expect(byTestId('palette-hit').map((hit) => hit.dataset.value)).toEqual(['vault:harbour lights']);
  await press(input, 'Enter');
  expect(byTestId('vault-panel')).toHaveLength(1);
  expect(document.querySelector<HTMLInputElement>('#vault-search')?.value).toBe('harbour lights');
  expect(calls).toContainEqual(['--json', 'vault', 'search', '--', 'harbour lights']);
  expect(byTestId('vault-results-said')[0]?.textContent).toBe('No items match "harbour lights".');
});

test('Search Mesa shows no matches and Escape returns keyboard focus', async () => {
  const byTestId = await renderWithMesa(<App />, fakeBridge().bridge);
  const trigger = byTestId('search-trigger')[0];
  trigger?.focus();
  await click(trigger);
  const input = byTestId('palette-query')[0] as HTMLInputElement;
  await searchFor('nothing-matches');
  expect(byTestId('palette-empty')).toHaveLength(1);
  await press(input, 'Escape');
  expect(byTestId('command-palette')).toHaveLength(0);
  expect(document.activeElement).toBe(trigger);
});

test('an action chosen in Search Mesa keeps the focus it moves: Profile settings, on its menu', async () => {
  const byTestId = await renderWithMesa(<App />, fakeBridge().bridge);
  const trigger = byTestId('search-trigger')[0];
  trigger?.focus();
  await click(trigger);
  const profile = byTestId('palette-hit').find((hit) =>
    hit.textContent?.includes('Profile settings'),
  );
  // Focused first, as Tab or a pointer press leaves it: the palette's focus trap now holds it.
  await act(async () => profile?.focus());
  await click(profile);
  // The dialog hands focus back on a timer once it closes: wait past it.
  await act(async () => new Promise((resolve) => setTimeout(resolve, 10)));
  const summary = document.activeElement as HTMLElement;
  expect(summary.tagName).toBe('SUMMARY');
  expect((summary.parentElement as HTMLDetailsElement).open).toBe(true);
});

test('Search Mesa disables New session when no project can start, and starts one when one can', async () => {
  const empty = await renderWithMesa(<App />, fakeBridge().bridge);
  await click(empty('search-trigger')[0]);
  expect(
    empty('palette-hit')
      .find((hit) => hit.textContent?.includes('New session'))
      ?.getAttribute('aria-disabled'),
  ).toBe('true');
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    open: () => envelope(managedRow('dddddddd')),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('search-trigger')[0]);
  await click(byTestId('palette-hit').find((hit) => hit.textContent?.includes('New session')));
  // The first project that exists, as nothing is in view.
  expect(calls).toContainEqual(['--json', 'open', '--no-parent', '--', 'lantern-cove']);
});

test('shortcut settings validate conflicts and update the active profile key', async () => {
  let shortcuts = { ...DEFAULT_SHORTCUTS } as Config['shortcuts'];
  const config = (): Config => ({
    vault: '/h/vault',
    vaultCapture: true,
    defaultAgent: 'claude',
    skills: [],
    decisions: { model: 'none', threshold: 0.7, experimental: true },
    sessions: {
      log: true,
      statusLineCost: false,
      prEvents: false,
      childReports: true,
      reportHoldSeconds: 120,
      sleepAfterMinutes: 0,
      workerSleepMinutes: 0,
      guidelines: true,
      keepAwake: 'off',
      coordinatorAllows: false,
      continueAfterLimit: false,
      botView: 'structured',
      autoName: true,
    },
    sharing: { enabled: true, store: 'mesa' },
    usage: {
      dailyAlertUsd: 0,
      weeklyAlertUsd: 0,
      monthlyAlertUsd: 0,
      limitWarnAt: 80,
      limits: { antigravity: 'on' },
      polling: { claude: 'on', codex: 'on' },
      prices: {},
    },
    sidebar: { tabStyle: 'compact' },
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
    notifications: {
      quiet: false,
      visualAlert: true,
      inputRequired: 'sound',
      finished: 'silent',
      subagent: 'silent',
      doctor: 'silent',
      automation: 'silent',
    },
    phone: { push: 'away', awayAfter: 5, finished: true },
    application: { warnBeforeQuit: true, backupOnClose: false },
    onboarding: {
      status: 'complete',
      step: 0,
      discovery: 'complete',
      decisionTip: 'dismissed',
      phoneBeta: 'dismissed',
      botsTour: 'dismissed',
      chatTip: 'dismissed',
      slackTip: 'dismissed',
    },
    appearance: {
      theme: 'system',
      font: 'plex',
      fontSize: 16,
      diffFontSize: 13,
      fileTreeFontSize: 14,
      density: 'comfortable',
      colorVision: 'normal',
      statusBar: true,
      statusBarLayout: 'compact',
      statusBarPercent: 'used',
      statusBarHidden: [],
    },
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
      cleanupAfterDays: 0,
    },
    shortcuts,
    projects: { sort: 'name' },
    grid: { groups: [] },
    run: { permissionMode: 'acceptEdits', allowedTools: [] },
    agents: { claude: {}, codex: {}, antigravity: {} },
    git: {
      commitMessageRecipe: 'Write the commit message for: {stagedFiles}',
      pullRequestRecipe: 'Write the pull request for: {commits}',
    },
    update: {},
    keys: {},
  });
  const { bridge, calls } = fakeBridge({
    config: () => envelope(config()),
    'config set': (args) => {
      const value = JSON.parse(args.at(-1) ?? '""');
      shortcuts = { ...shortcuts, search: value };
      return envelope({ path: 'shortcuts.search', value });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-shortcuts')[0]);
  await click(
    document.querySelector<HTMLButtonElement>('[aria-label="Customize Command palette"]') ??
      undefined,
  );
  // Cancelable, as a real key press is: the dialog prevents Escape while recording.
  const record = (key: string) => press(byTestId('shortcut-search')[0], key, { metaKey: true });
  const said = () => byTestId('shortcut-settings')[0]?.querySelector('[role="alert"]')?.textContent;
  // Escape while recording cancels the recording and keeps the dialog open.
  expect(byTestId('shortcut-search')).toHaveLength(1);
  await record('Escape');
  expect(byTestId('shortcut-settings')).toHaveLength(1);
  expect(byTestId('shortcut-search')).toHaveLength(0);
  await click(
    document.querySelector<HTMLButtonElement>('[aria-label="Customize Command palette"]') ??
      undefined,
  );
  await record('q');
  expect(said()).toContain('common window keys are reserved');
  await record('1');
  expect(said()).toBe('Already used by Go to Sessions.');
  await record('p');
  expect(said()).toBe('Already used by Go to file.');
  expect(calls.some((args) => args[2] === 'set')).toBe(false);
  await record('j');
  expect(said()).toBe('Already used by Move between the session and the pane.');
  await record('g');
  expect(calls).toContainEqual(['--json', 'config', 'set', '--', 'shortcuts.search', '"Mod+G"']);
  await act(async () => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', metaKey: true }));
  });
  expect(byTestId('command-palette')).toHaveLength(0);
  await act(async () => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'g', metaKey: true }));
  });
  expect(byTestId('command-palette')).toHaveLength(1);
});

test('appearance preference saves through config and updates the live app theme', async () => {
  const baseline = (await fakeBridge().bridge(['--json', 'config'])) as { data: Config };
  let config = baseline.data;
  const { bridge, calls } = fakeBridge({
    config: () => envelope(config),
    'config set': (args) => {
      const value = JSON.parse(args.at(-1) ?? '""');
      config = { ...config, appearance: { ...config.appearance, theme: value } };
      return envelope({ path: 'appearance.theme', value });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('open-settings')[0]);
  await click(
    [
      ...(byTestId('settings')[0]?.querySelectorAll<HTMLButtonElement>('[role="radio"]') ?? []),
    ].find((button) => button.textContent === 'Dark'),
  );
  expect(calls).toContainEqual(['--json', 'config', 'set', '--', 'appearance.theme', '"dark"']);
  expect(document.documentElement.dataset.theme).toBe('dark');
});

test('a preference slider saves the value it is released on, once', async () => {
  const written = deferred();
  const { bridge, calls } = fakeBridge({ 'config set': () => written.promise });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('open-settings')[0]);
  const slide = async (id: string, value: string) => {
    const slider = document.getElementById(id) as HTMLInputElement;
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(
        slider,
        value,
      );
      slider.dispatchEvent(new Event('input', { bubbles: true }));
    });
    return slider;
  };
  for (const value of ['17', '18', '19']) await slide('appearance-size', value);
  const slider = await slide('appearance-size', '20');
  expect(slider.getAttribute('aria-valuetext')).toBe('20');
  expect(calls.filter((args) => args[2] === 'set')).toEqual([]);
  await act(async () => slider.dispatchEvent(new PointerEvent('pointerup', { bubbles: true })));
  await act(async () => written.resolve(envelope({ path: 'appearance.fontSize', value: 20 })));
  expect(calls.filter((args) => args[2] === 'set')).toEqual([
    ['--json', 'config', 'set', '--', 'appearance.fontSize', '20'],
  ]);
});

test('palette inserts a saved multiline prompt in the selected session without sending it', async () => {
  const text = 'Review this change\n\n  Keep the indentation.\n';
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
    prompts: () => envelope([{ name: 'Review', text }]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(byTestId('selected-session')).toHaveLength(1);
  await click(byTestId('search-trigger')[0]);
  await click(
    byTestId('palette-hit').find((hit) => hit.textContent?.includes('Insert saved prompt')),
  );
  const field = document.querySelector('textarea[name="prompt"]') as HTMLTextAreaElement;
  expect(field.value).toBe(text);
  // Where the person can see it: the message box open, the field focused.
  expect(field.checkVisibility()).toBe(true);
  expect(document.activeElement).toBe(field);
  expect(calls.some((args) => args.includes('send'))).toBe(false);
});

test('quitting can be cancelled, and a failed close-time backup keeps the app open', async () => {
  const baseline = (await fakeBridge().bridge(['--json', 'config'])) as { data: Config };
  const config = { ...baseline.data, application: { warnBeforeQuit: true, backupOnClose: true } };
  let backupFails = true;
  let requestClose: ((event: { preventDefault: () => void }) => void) | undefined;
  let closes = 0;
  const platform = fakePlatform({
    lifecycle: {
      onCloseRequested: async (handler) => {
        requestClose = handler;
        return () => {};
      },
      close: async () => {
        closes++;
      },
    },
  });
  const { bridge, calls } = fakeBridge({
    config: () => envelope(config),
    'backup create': () =>
      backupFails ? failure('backup failed') : envelope({ path: '/invented/backup.json' }),
  });
  const byTestId = await renderWithMesa(<App />, bridge, platform);
  const request = async () => act(async () => requestClose?.({ preventDefault: () => {} }));
  await request();
  expect(byTestId('quit-dialog')).toHaveLength(1);
  await click(byTestId('quit-dialog')[0]?.querySelector('button') ?? undefined);
  expect(byTestId('quit-dialog')).toHaveLength(0);
  expect(closes).toBe(0);
  expect(calls.some((args) => args.includes('backup'))).toBe(false);
  await request();
  await click(byTestId('confirm-quit')[0]);
  expect(closes).toBe(0);
  expect(byTestId('quit-dialog')).toHaveLength(1);
  backupFails = false;
  await click(byTestId('confirm-quit')[0]);
  expect(closes).toBe(1);
  expect(calls.filter((args) => args.includes('backup'))).toHaveLength(2);
});

test("on a new Mac the company's page comes before the setup, with no profile yet", async () => {
  const { bridge } = fakeBridge({
    config: () => failure('config.yaml not found', 'not_found'),
    'company welcome': () =>
      envelope({
        managed: true,
        seen: false,
        company: 'Larkfield',
        sets: ['Agents ask before they act'],
        sees: [],
        hides: ['What you ask an agent, or its answers'],
        record: false,
        signIn: false,
        will: [],
        sends: null,
        needs: { recordKey: null, shareKey: false },
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(byTestId('onboarding')).toHaveLength(1);
  expect(byTestId('company-welcome')).toHaveLength(1);
});

test('onboarding resumes at its step and runs again from Settings without starting an agent', async () => {
  const baseline = (await fakeBridge().bridge(['--json', 'config'])) as { data: Config };
  let config = { ...baseline.data, onboarding: { status: 'active' as const, step: 1 } };
  const { bridge, calls } = fakeBridge({
    config: () => envelope(config),
    'config set': (args) => {
      const path = args.at(-2) ?? '';
      const value = JSON.parse(args.at(-1) ?? 'null');
      config = {
        ...config,
        onboarding:
          path === 'onboarding'
            ? value
            : { ...config.onboarding, [path.split('.').at(-1) ?? '']: value },
      };
      return envelope({ path, value });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(
    document.querySelector('[data-testid="step-section"] button[aria-expanded="true"]')
      ?.textContent,
  ).toBe('3Your projects and conversations');
  await click(byTestId('nav-doctor')[0]);
  expect(byTestId('onboarding')).toHaveLength(0);
  await click(byTestId('open-settings')[0]);
  const buttons = (testId: string) => [...(byTestId(testId)[0]?.querySelectorAll('button') ?? [])];
  await click(buttons('settings').find((button) => button.textContent === 'Run again'));
  expect(
    document.querySelector('[data-testid="step-section"] button[aria-expanded="true"]')
      ?.textContent,
  ).toBe('2What sessions need');
  expect(calls.some((args) => args.includes('open'))).toBe(false);
});

test('the avatar shows the profile and doctor verdict, without vault details or a log form', async () => {
  const healthy = await renderWithMesa(<App />, fakeBridge().bridge);
  expect(healthy('profile-summary')[0]?.textContent).toBe('Profile: default | Doctor: ok');
  // The verdict's colour comes from its data-health (theme tokens), not an inline style.
  expect(healthy('doctor-health')[0]?.dataset.health).toBe('healthy');

  const sick = fakeBridge({
    doctor: () =>
      envelope(
        report([{ name: 'tmux', ok: false, status: 'fail', hint: '' }], {
          healthy: false,
          summary: 'nothing can run without tmux',
        }),
      ),
    'vault status': () => envelope({ path: '/h/vault', ok: false, missing: ['receipts'] }),
  });
  const byTestId = await renderWithMesa(<App />, sick.bridge);
  expect(byTestId('vault-status')).toEqual([]);
  expect(byTestId('log-box')).toEqual([]);
  expect(byTestId('profile-summary')[0]?.textContent).not.toContain('/h/vault');
  expect(byTestId('doctor-health')[0]?.textContent).toBe('Doctor: needs attention');
  expect(byTestId('doctor-health')[0]?.dataset.health).toBe('unhealthy');
});

test('a failure shows once in the toast, and a missing profile not at all: the first run says so', async () => {
  const notInit = failure('config.yaml not found; run mesa init --vault <path>');
  const { bridge } = fakeBridge({
    config: () => notInit,
    'vault status': () => notInit,
    projects: () => notInit,
    doctor: () => {
      throw new Error('mesa exited with code 1: boom');
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(toastTexts(byTestId)).toEqual(['mesa exited with code 1: boom']);
});

test('Open in Obsidian runs mesa vault open; a failure shows in the toast', async () => {
  const { bridge, calls } = fakeBridge({
    'vault list': () => envelope({ vault: '/h/vault', total: 0, items: [] }),
    'vault open': () =>
      envelope({ opened: true, method: 'uri', target: 'obsidian://open?vault=vault' }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-vault')[0]);
  await click(byTestId('open-vault')[0]);
  expect(calls).toContainEqual(['--json', 'vault', 'open']);
  expect(byTestId('toast')).toHaveLength(0);

  const unknown = fakeBridge({
    'vault list': () => envelope({ vault: '/h/vault', total: 0, items: [] }),
    'vault open': () =>
      failure(
        'Obsidian does not know the vault /h/vault yet: open it once with "Open folder as vault" in Obsidian, then retry',
      ),
  });
  const again = await renderWithMesa(<App />, unknown.bridge);
  await click(again('nav-vault')[0]);
  await click(again('open-vault')[0]);
  expect(again('toast')[0]?.textContent).toContain('Open folder as vault');
});

/** Sends through the selected session's actions. */
async function send(prompt: string) {
  await sessionAction('Send a message');
  const field = document.querySelector<HTMLTextAreaElement>('[aria-label="Prompt for aaaaaaaa"]');
  if (!field) throw new Error('Missing selected session prompt');
  field.value = prompt;
  await act(async () =>
    field.closest('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })),
  );
}

test('sending a prompt shows no banner: the terminal shows it arrive', async () => {
  const { bridge } = fakeBridge({
    resize: (args) => envelope({ session: args[3], target: 'x', cols: 80, rows: 24 }),
    sessions: () => envelope([managedRow('aaaaaaaa')]),
    send: () => envelope({ sent: true, session: 'aaaaaaaa', from: null, chars: 5 }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await send('hello');
  expect(toasts(byTestId)).toEqual([]);
});

test("a failure, or a dropped confirmation's warning, is an alert: warm, once, and it stays", async () => {
  vi.useFakeTimers();
  try {
    let fails = true;
    const { bridge } = fakeBridge({
      resize: (args) => envelope({ session: args[3], target: 'x', cols: 80, rows: 24 }),
      sessions: () => envelope([managedRow('aaaaaaaa')]),
      send: () =>
        fails
          ? failure('session aaaaaaaa waits on a person')
          : envelope({
              sent: true,
              session: 'aaaaaaaa',
              from: null,
              chars: 5,
              warning: 'no receipt',
            }),
    });
    const byTestId = await renderWithMesa(<App />, bridge);
    await send('hello');
    await send('hello');
    fails = false;
    await send('hello');
    await act(async () => vi.advanceTimersByTime(2 * CONFIRMATION_MS));
    expect(toasts(byTestId)).toEqual([
      ['alert', 'session aaaaaaaa waits on a person'],
      ['alert', 'no receipt'],
    ]);
  } finally {
    vi.useRealTimers();
  }
});

test('a native Mesa project link opens the validated clone form and waits for confirmation', async () => {
  const link = 'mesa://clone?url=https%3A%2F%2Fexample.com%2Fteam%2Flantern-cove.git';
  let opened: (urls: string[]) => void = () => {};
  const { bridge, calls } = fakeBridge({
    'projects clone': () =>
      envelope({ name: 'lantern-cove', path: '/tmp/lantern-cove', created: true, receipt: null }),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => [link],
        onOpen: async (handler) => {
          opened = handler;
          return () => {};
        },
      },
    }),
  );
  expect(byTestId('projects-screen')).toHaveLength(0);
  expect((byTestId('repository-url')[0] as HTMLInputElement).value).toBe(link);
  expect(calls.some((args) => args[1] === 'projects' && args[2] === 'clone')).toBe(false);
  await click(byTestId('clone-project')[0]);
  expect(
    calls.filter((args) => args.join(' ') === `--json projects clone -- ${link}`),
  ).toHaveLength(1);
  await act(async () => opened([link]));
  expect((byTestId('repository-url')[0] as HTMLInputElement).value).toBe(link);
});

test('a failed native project link can be opened again', async () => {
  const link = 'mesa://clone?url=https%3A%2F%2Fexample.com%2Fretry.git';
  const { bridge, calls } = fakeBridge({
    'projects clone': () => failure('git clone failed: offline'),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      deepLinks: {
        current: async () => [link],
        onOpen: async () => () => {},
      },
    }),
  );
  await click(byTestId('clone-project')[0]);
  expect((byTestId('repository-url')[0] as HTMLInputElement).value).toBe(link);
  await click(byTestId('clone-project')[0]);
  expect(
    calls.filter((args) => args.join(' ') === `--json projects clone -- ${link}`),
  ).toHaveLength(2);
  await click(
    [
      ...(byTestId('clone-project-dialog')[0]?.querySelectorAll<HTMLButtonElement>('button') ?? []),
    ].find((button) => button.textContent === 'Cancel'),
  );
  expect(byTestId('clone-project-dialog')).toHaveLength(0);
});

test('authorized native delivery and a click from before app launch open the exact session', async () => {
  const target = { kind: 'session' as const, id: 'aaaaaaaa' };
  const notice = {
    kind: 'notice' as const,
    id: '2026-09-24T12:00:01.000Z:abc123',
    ids: ['2026-09-24T12:00:01.000Z:abc123'],
    title: 'Session turn finished',
    body: 'Session aaaaaaaa',
    sound: false,
    target,
  };
  const sent: string[] = [];
  let opened:
    | ((
        destination:
          | typeof target
          | { kind: 'inbox' }
          | { kind: 'doctor' }
          | { kind: 'automations' },
      ) => void)
    | undefined;
  const { bridge, calls } = fakeBridge({
    sessions: () => envelope([managedRow('aaaaaaaa')]),
    'notifications delivery --claim': () => envelope(notice),
  });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      notifications: {
        status: async () => ({
          authorization: 'authorized',
          alertsEnabled: true,
          soundsEnabled: true,
        }),
        requestPermission: async () => {
          throw new Error('permission must be requested by a person');
        },
        send: async (item) => void sent.push(item.id),
        onOpen: async (handler) => {
          opened = handler;
          return () => {};
        },
        takeOpened: async () => target,
      },
    }),
  );
  expect(sent).toEqual([notice.id]);
  expect(
    calls.some(
      (args) => args[1] === 'notifications' && args[2] === 'delivery' && args.includes('--claim'),
    ),
  ).toBe(true);
  expect(byTestId('terminal-aaaaaaaa')).toHaveLength(1);
  await act(async () => opened?.(target));
  expect(byTestId('terminal-aaaaaaaa')).toHaveLength(1);
  await act(async () => opened?.({ kind: 'doctor' }));
  expect(byTestId('doctor-panel')).toHaveLength(1);
});

test('a dismissed macOS notification request remains optional', async () => {
  const status = {
    authorization: 'not-determined' as const,
    alertsEnabled: false,
    soundsEnabled: false,
  };
  let requests = 0;
  const { bridge } = fakeBridge({ 'notifications list': () => envelope([]) });
  const byTestId = await renderWithMesa(
    <App />,
    bridge,
    fakePlatform({
      notifications: {
        status: async () => status,
        requestPermission: async () => {
          requests++;
          throw new Error('notification permission was not granted');
        },
        send: async () => {},
        onOpen: async () => () => {},
        takeOpened: async () => null,
      },
    }),
  );
  await click(byTestId('open-settings')[0]);
  await click(
    [
      ...document.querySelectorAll<HTMLButtonElement>('[aria-label="Settings categories"] button'),
    ].find((button) => button.textContent === 'Notifications'),
  );
  expect(requests).toBe(0);
  await click(
    [...document.querySelectorAll('button')].find(
      (button) => button.textContent === 'Enable notifications',
    ),
  );
  expect(requests).toBe(1);
  expect(byTestId('notification-settings')[0]?.textContent).toContain(
    'notification permission was not granted',
  );
  expect(byTestId('notification-settings')[0]?.textContent).toContain('Enable notifications');
});

test('a usage threshold alerts during session work and opens Usage', async () => {
  const zero = {
    events: 0,
    input: 0,
    output: 0,
    cacheRead: 0,
    cacheWrite: 0,
    estimatedCostUsd: 0,
    excluded: 0,
  };
  const { bridge } = fakeBridge({
    usage: () =>
      envelope({
        rows: [],
        unknown: [],
        periods: { today: zero, '7d': zero, '30d': zero, '90d': zero, month: zero },
        daily: [],
        breakdown: [],
        agents: [],
        alerts: [{ period: 'today', thresholdUsd: 1, knownCostUsd: 1.5 }],
      }),
    rewind: () =>
      envelope({
        from: '2026-09-22',
        through: '2026-09-29',
        timezone: 'UTC',
        notes: [],
        sessions: [],
        usage: zero,
        missing: [],
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(toastTexts(byTestId)).toContain(
    'Known estimated today cost reached your $1.00 alert. Agents keep running.',
  );
  await click(byTestId('toast-link')[0]);
  expect(byTestId('usage-panel')).toHaveLength(1);
});

test('the sidebar Vault destination opens the vault inventory', async () => {
  const { bridge } = fakeBridge({
    'vault list': () =>
      envelope({
        vault: '/h/vault',
        total: 1,
        items: [
          {
            path: 'index.md',
            kind: 'markdown',
            category: 'index',
            size: 8,
            modified: '2026-09-24T12:00:00.000Z',
          },
        ],
      }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  expect(byTestId('vault-panel')).toEqual([]);
  await click(byTestId('nav-vault')[0]);
  expect(byTestId('nav-vault')[0]?.getAttribute('aria-current')).toBe('page');
  expect(byTestId('vault-panel')[0]?.textContent).toContain('1 item in /h/vault');
  expect(byTestId('vault-file').map((row) => row.dataset.kind)).toEqual(['markdown']);
});

test('project sorting reorders sidebar folders without replacing the current workspace or adding visits', async () => {
  const { bridge, calls } = fakeBridge({
    projects: (args) =>
      envelope(args.includes('most-visited') ? [...PROJECTS].reverse() : PROJECTS),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  const workspace = byTestId('project-workspace')[0];
  const visits = calls.filter((args) => args[1] === 'projects' && args[2] === 'visit').length;
  await click(byTestId('project-sort')[0]);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
      (item) => item.textContent?.trim() === 'Most visited',
    ),
  );
  expect(byTestId('sidebar-project').map((item) => item.textContent)).toEqual([
    'tide',
    'lantern-cove',
  ]);
  expect(byTestId('project-workspace')[0]).toBe(workspace);
  expect(calls.filter((args) => args[1] === 'projects' && args[2] === 'visit')).toHaveLength(
    visits,
  );
  expect(calls).toContainEqual(['--json', 'projects', '--sort', 'most-visited']);
  expect(byTestId('projects-screen')).toHaveLength(0);
  expect(byTestId('nav-projects')).toHaveLength(0);
});

test('selecting projects under the saved recent sort records visits but never reorders the sidebar; a picked sort is saved', async () => {
  const base = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
  const visited: string[] = [];
  const { bridge, calls } = fakeBridge({
    config: () => envelope({ ...base, projects: { sort: 'recent' } }),
    // The real recent sort: the latest visit first.
    projects: () =>
      envelope(
        [...PROJECTS].sort((a, b) => visited.lastIndexOf(b.name) - visited.lastIndexOf(a.name)),
      ),
    'projects visit': (args) => {
      visited.push(args.at(-1) ?? '');
      return envelope({ name: args.at(-1), visits: 1 });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const order = () => byTestId('sidebar-project').map((item) => item.textContent);
  await openProject(byTestId, 1);
  const before = order();
  expect(calls).toContainEqual(['--json', 'projects', '--sort', 'recent']);
  for (const index of [0, 1, 0]) {
    await click(byTestId('sidebar-project')[index]);
    expect(order()).toEqual(before);
  }
  expect(visited).toEqual(['tide', 'lantern-cove', 'tide', 'lantern-cove']);
  await click(byTestId('project-sort')[0]);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
      (item) => item.textContent?.trim() === 'Name',
    ),
  );
  expect(calls).toContainEqual(['--json', 'config', 'set', '--', 'projects.sort', '"name"']);
  expect(calls).toContainEqual(['--json', 'projects', '--sort', 'name']);
});

test('the visual alert badges the Dock and dots the Sessions tab with the waiting count', async () => {
  vi.useFakeTimers();
  try {
    const base = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
    let visualAlert = true;
    const question = managedRow('dddddddd', {
      lastState: {
        state: 'waiting-question',
        confidence: 0.95,
        at: '2026-09-25T12:00:00.000Z',
        source: 'hook',
      },
    });
    // An exited session that last waited no longer waits: its agent is gone.
    const gone = managedRow('eeeeeeee', { ...question, id: 'eeeeeeee', alive: false });
    let rows: TreeRow[] = [asking, question, gone, busy];
    const { bridge, calls } = fakeBridge({
      projects: () => envelope(PROJECTS),
      sessions: () => envelope(rows),
      config: () => envelope({ ...base, notifications: { ...base.notifications, visualAlert } }),
      'config set': (args) => {
        visualAlert = JSON.parse(args.at(-1) ?? 'true');
        return envelope({ path: 'notifications.visualAlert', value: visualAlert });
      },
    });
    const events = fakeSessionEvents();
    const platform = fakePlatform({ sessions: events.host });
    const byTestId = await renderWithMesa(<App />, bridge, platform);
    const dot = () => byTestId('sessions-waiting')[0]?.getAttribute('aria-label');
    const poll = () => act(async () => events.push());
    expect(platform.badges.at(-1)).toBe(2);
    expect(dot()).toBe('2 waiting for input');

    rows = [busy];
    await poll();
    expect(platform.badges.at(-1)).toBe(0);
    expect(dot()).toBeUndefined();

    rows = [asking, busy];
    await poll();
    expect(platform.badges.at(-1)).toBe(1);
    expect(dot()).toBe('1 waiting for input');

    await click(byTestId('open-settings')[0]);
    await click(
      [
        ...document.querySelectorAll<HTMLButtonElement>(
          '[aria-label="Settings categories"] button',
        ),
      ].find((button) => button.textContent === 'Notifications'),
    );
    await click(document.getElementById('notifications-visual-alert') ?? undefined);
    expect(calls).toContainEqual([
      '--json',
      'config',
      'set',
      '--',
      'notifications.visualAlert',
      'false',
    ]);
    expect(platform.badges.at(-1)).toBe(0);
    expect(dot()).toBeUndefined();
    // Off stays off as sessions keep waiting.
    await poll();
    expect(platform.badges.at(-1)).toBe(0);
  } finally {
    vi.useRealTimers();
  }
});

/** The app over one limited session, with sessions.continueAfterLimit `on`, a minute after start. */
async function limitedApp(on: boolean) {
  const healthy = (await fakeBridge().bridge(['--json', 'config'])) as { data: Config };
  const { bridge, calls } = fakeBridge({
    config: () =>
      envelope({ ...healthy.data, sessions: { ...healthy.data.sessions, continueAfterLimit: on } }),
    sessions: () =>
      envelope([
        managedRow('aaaaaaaa', {
          limited: { at: '2026-09-25T12:00:00.000Z', resets: '2026-09-25T13:00:00.000Z' },
        }),
      ]),
    'sessions continue-limited': () => envelope({ sessions: [] }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await act(async () => vi.advanceTimersByTime(60_000));
  return {
    badge: byTestId('session-limited')[0]?.textContent,
    runs: calls.filter((a) => a[1] === 'sessions' && a[2] === 'continue-limited').length,
  };
}

test('with sessions.continueAfterLimit on, the minute pass continues limited sessions', async () => {
  vi.useFakeTimers();
  try {
    const { badge, runs } = await limitedApp(true);
    expect(runs).toBe(2);
    expect(badge).toMatch(/^Limit, resumes /);
  } finally {
    vi.useRealTimers();
  }
});

test('with sessions.continueAfterLimit off, nothing is sent and the badge still shows', async () => {
  vi.useFakeTimers();
  try {
    const { badge, runs } = await limitedApp(false);
    expect(runs).toBe(0);
    expect(badge).toMatch(/^Limit, resumes /);
  } finally {
    vi.useRealTimers();
  }
});

test('with sessions.prEvents on, the app delivers PR events on an interval and when a session goes idle', async () => {
  vi.useFakeTimers();
  try {
    let state: 'working' | 'idle' = 'working';
    const healthy = (await fakeBridge().bridge(['--json', 'config'])) as { data: Config };
    const { bridge, calls } = fakeBridge({
      config: () =>
        envelope({ ...healthy.data, sessions: { ...healthy.data.sessions, prEvents: true } }),
      sessions: () =>
        envelope([
          managedRow('aaaaaaaa', {
            lastState: { state, confidence: 0.95, at: '2026-09-25T12:00:00.000Z', source: 'hook' },
          }),
        ]),
      'pr-events --deliver': () =>
        envelope({ gh: { state: 'ready' }, deliveries: [], problems: [] }),
    });
    const delivered = () => calls.filter((args) => args[1] === 'pr-events').length;
    const events = fakeSessionEvents();
    await renderWithMesa(<App />, bridge, fakePlatform({ sessions: events.host }));
    expect(calls.filter((args) => args[1] === 'pr-events')).toEqual([
      ['--json', 'pr-events', '--deliver'],
    ]);
    // Still working: the board's next look sends nothing more.
    await act(async () => events.push());
    expect(delivered()).toBe(1);
    // The session goes idle: one pass at once.
    state = 'idle';
    await act(async () => events.push());
    expect(delivered()).toBe(2);
    await act(async () => events.push());
    expect(delivered()).toBe(2);
    // And one each interval.
    await act(async () => vi.advanceTimersByTime(60_000));
    expect(delivered()).toBe(3);
  } finally {
    vi.useRealTimers();
  }
});

test('with sessions.prEvents off, the app never delivers PR events', async () => {
  vi.useFakeTimers();
  try {
    let state: 'working' | 'idle' = 'working';
    const { bridge, calls } = fakeBridge({
      sessions: () =>
        envelope([
          managedRow('aaaaaaaa', {
            lastState: { state, confidence: 0.95, at: '2026-09-25T12:00:00.000Z', source: 'hook' },
          }),
        ]),
    });
    await renderWithMesa(<App />, bridge);
    state = 'idle';
    await act(async () => vi.advanceTimersByTime(62_000));
    expect(calls.filter((args) => args[1] === 'pr-events')).toEqual([]);
  } finally {
    vi.useRealTimers();
  }
});

test('with sessions.childReports on (the default), the app delivers child reports at start and when a session goes idle', async () => {
  vi.useFakeTimers();
  try {
    let state: 'working' | 'idle' = 'working';
    const healthy = (await fakeBridge().bridge(['--json', 'config'])) as { data: Config };
    const { bridge, calls } = fakeBridge({
      config: () =>
        envelope({ ...healthy.data, sessions: { ...healthy.data.sessions, childReports: true } }),
      sessions: () =>
        envelope([
          managedRow('aaaaaaaa', {
            lastState: { state, confidence: 0.95, at: '2026-09-25T12:00:00.000Z', source: 'hook' },
          }),
        ]),
      'reports --deliver': () => envelope({ deliveries: [] }),
    });
    const delivered = () =>
      calls.filter((args) => args[1] === 'reports' && args[2] === '--deliver').length;
    const events = fakeSessionEvents();
    await renderWithMesa(<App />, bridge, fakePlatform({ sessions: events.host }));
    expect(delivered()).toBe(1);
    state = 'idle';
    await act(async () => events.push());
    expect(delivered()).toBe(2);
  } finally {
    vi.useRealTimers();
  }
});

test('a held child report goes out as its hold ends, before the next interval', async () => {
  vi.useFakeTimers();
  try {
    let heldUntil: string | undefined = new Date(Date.now() + 20_000).toISOString();
    const { bridge, calls } = fakeBridge({
      'reports --deliver': () =>
        envelope({ deliveries: [], held: heldUntil ? [{ kind: 'done', heldUntil }] : [] }),
    });
    const delivered = () =>
      calls.filter((args) => args[1] === 'reports' && args[2] === '--deliver').length;
    await renderWithMesa(<App />, bridge);
    const before = delivered();
    heldUntil = undefined;
    await act(async () => vi.advanceTimersByTime(19_000));
    expect(delivered()).toBe(before);
    await act(async () => vi.advanceTimersByTime(2_000));
    expect(delivered()).toBe(before + 1);
  } finally {
    vi.useRealTimers();
  }
});

test('the Sessions and Projects tabs go back to the session and project last shown, on its tab', async () => {
  const { bridge } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa'), managedRow('bbbbbbbb')]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const sidebarTab = (label: string) =>
    click(
      [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find((tab) =>
        tab.textContent?.startsWith(label),
      ),
    );
  // The second session, then a project's Git tab.
  await click(byTestId('sidebar-session')[1]);
  expect(byTestId('selected-session')[0]?.textContent).toContain('bbbbbbbb');
  await openProject(byTestId);
  await click(
    [...document.querySelectorAll<HTMLElement>('button')].find((b) => b.textContent === 'git'),
  );
  await sidebarTab('Sessions');
  expect(byTestId('selected-session')[0]?.textContent).toContain('bbbbbbbb');
  // Projects opens that project again, on Git, with no project picked.
  await sidebarTab('Projects');
  expect(byTestId('project-workspace')).toHaveLength(1);
  expect(
    [...document.querySelectorAll<HTMLElement>('[aria-current="page"]')].map((e) => e.textContent),
  ).toContain('git');
});

test('worktree cards start a session in a worktree, recycle it, and remove one with work after Delete anyway', async () => {
  const preview = (action: string, extra = {}) => ({
    action,
    project: 'lantern-cove',
    token: `${action}-token`,
    paths: ['/h/feature'],
    branch: 'feature',
    holders: [],
    changes: [],
    ignored: [],
    unpublished: false,
    allowed: true,
    reasons: [],
    forceable: false,
    ...extra,
  });
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    'worktrees list': () =>
      envelope([
        { path: '/h/src/lantern-cove', main: true, state: 'ready', branch: 'main', holders: [] },
        { path: '/h/feature', main: false, state: 'ready', branch: 'feature', holders: [] },
      ]),
    'worktrees preview': (args) =>
      envelope(
        args.includes('--action=remove')
          ? preview('remove', {
              allowed: false,
              forceable: true,
              reasons: ['worktree has changed or untracked files'],
              changes: [' M src/app.ts'],
            })
          : preview('recycle', { base: 'origin/main' }),
      ),
    'worktrees apply': (args) =>
      envelope({
        action: args.includes('--action=remove') ? 'remove' : 'recycle',
        paths: ['/h/feature'],
        branch: 'feature',
        base: 'origin/main',
        receipt: null,
      }),
    open: () => envelope(managedRow('dddddddd')),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  const action = (label: string) =>
    click(document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined);
  // main has New session only; a linked worktree has all three.
  expect(document.querySelector('[aria-label="Recycle main"]')).toBeNull();
  await action('New session in feature');
  expect(calls).toContainEqual([
    '--json',
    'open',
    '--no-parent',
    '--checkout=/h/feature',
    '--',
    'lantern-cove',
  ]);

  await openProject(byTestId);
  await action('Recycle feature');
  expect(byTestId('worktree-dialog')[0]?.textContent).toContain(
    'Resets it to origin/main, detached, for a new session. Branch feature stays.',
  );
  await click(byTestId('worktree-confirm')[0]);
  expect(calls).toContainEqual([
    '--json',
    'worktrees',
    'apply',
    '--action=recycle',
    '--token=recycle-token',
    '--',
    'lantern-cove',
    '/h/feature',
  ]);

  await action('Remove feature');
  const dialog = byTestId('worktree-dialog')[0];
  expect(dialog?.textContent).toContain('Worktree has unsaved work');
  expect(byTestId('worktree-reasons')[0]?.textContent).toContain(' M src/app.ts');
  expect(byTestId('worktree-confirm')[0]?.textContent).toBe('Delete anyway');
  await click(byTestId('worktree-confirm')[0]);
  expect(calls).toContainEqual([
    '--json',
    'worktrees',
    'apply',
    '--action=remove',
    '--token=remove-token',
    '--force',
    '--',
    'lantern-cove',
    '/h/feature',
  ]);
});

test('a worktree card shows its state: a session in it, its changes or clean, commits ahead, and age', async () => {
  const hour = new Date(Date.now() - 3_600_000).toISOString();
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () =>
      envelope([managedRow('aaaaaaaa', { worktree: { path: '/h/busy', branch: 'busy' } })]),
    'worktrees list': () =>
      envelope([
        { path: '/h/src/lantern-cove', main: true, state: 'ready', branch: 'main', holders: [] },
        {
          path: '/h/busy',
          main: false,
          state: 'ready',
          branch: 'busy',
          ahead: 3,
          createdAt: hour,
          changes: { staged: 0, modified: 0, untracked: 0 },
          holders: [{ id: 'aaaaaaaa', state: 'working', at: hour }],
        },
        {
          path: '/h/edits',
          main: false,
          state: 'ready',
          branch: 'edits',
          createdAt: hour,
          changes: { staged: 1, modified: 2, untracked: 0 },
          holders: [],
        },
        {
          path: '/h/tidy',
          main: false,
          state: 'ready',
          branch: 'tidy',
          changes: { staged: 0, modified: 0, untracked: 0 },
          holders: [],
        },
      ]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await openProject(byTestId);
  const [, busy, edits, tidy] = byTestId('worktree-card');
  expect(busy?.textContent).toContain('busy+3');
  expect(busy?.textContent).toContain('created 1h ago');
  expect(busy?.querySelector('[data-testid="worktree-status"]')?.textContent).toBe('working');
  // A session runs there: no New session; a click opens it.
  expect(document.querySelector('[aria-label="New session in busy"]')).toBeNull();
  expect(document.querySelector('[aria-label="Remove busy"]')).not.toBeNull();
  expect(edits?.querySelector('[data-testid="worktree-status"]')?.textContent).toBe(
    '2 modified, 1 staged',
  );
  expect(tidy?.querySelector('[data-testid="worktree-status"]')?.textContent).toBe('clean');
  await click(busy);
  expect(byTestId('selected-session')[0]?.textContent).toContain('aaaaaaaa');
  expect(calls.some((c) => c[1] === 'open')).toBe(false);
});

test.each(['global', 'project'])(
  'changing the folder refreshes the mounted %s Vault view',
  async (view) => {
    let config = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
    const { bridge } = fakeBridge({
      config: () => envelope(config),
      projects: () => envelope(PROJECTS),
      'config set': (args) => {
        config = { ...config, vault: JSON.parse(args.at(-1) ?? 'null') };
        return envelope({ path: 'vault', value: config.vault, receipt: null });
      },
      'vault list': () => envelope({ vault: config.vault, total: 0, items: [] }),
      'vault context': () =>
        envelope({
          project: 'lantern-cove',
          hub: null,
          index: [],
          decisions: [],
          goals: [],
          more: '',
          notes: [
            { path: 'wiki/current.md', title: config.vault, modified: '2026-10-02T12:00:00Z' },
          ],
        }),
    });
    const byTestId = await renderWithMesa(
      <App />,
      bridge,
      fakePlatform({ folder: '/h/changed-vault' }),
    );
    if (view === 'global') await click(byTestId('nav-vault')[0]);
    else {
      await openProject(byTestId);
      await openTab('vault');
    }
    const content = () =>
      byTestId(view === 'global' ? 'vault-panel' : 'vault-overview')[0]?.textContent;
    expect(content()).toContain('/h/vault');
    await click(byTestId('open-settings')[0]);
    await click(
      [...document.querySelectorAll('button')].find((button) =>
        button.textContent?.includes('Change folder'),
      ),
    );
    expect(content()).toContain('/h/changed-vault');
    expect(content()).not.toContain('/h/vault');
  },
);

test('the empty project Vault opens its existing Import tab', async () => {
  const byTestId = await renderWithMesa(
    <App />,
    fakeBridge({ projects: () => envelope(PROJECTS) }).bridge,
  );
  await openProject(byTestId);
  await openTab('vault');
  await click(
    [...document.querySelectorAll('button')].find((button) =>
      button.textContent?.includes('Import context'),
    ),
  );
  expect(byTestId('vault-overview')).toEqual([]);
  expect(document.querySelector('[aria-label="Paste a link"]')).not.toBeNull();
});

test('switching to an unreadable vault hides the former project notes and history during loading and after failure', async () => {
  let config = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
  const next = deferred();
  const { bridge } = fakeBridge({
    config: () => envelope(config),
    projects: () => envelope(PROJECTS),
    'config set': (args) => {
      config = { ...config, vault: JSON.parse(args.at(-1) ?? 'null') };
      return envelope({ path: 'vault', value: config.vault, receipt: null });
    },
    'vault context': () =>
      config.vault === '/h/vault'
        ? envelope({
            project: 'lantern-cove',
            hub: null,
            index: [],
            decisions: [],
            goals: [],
            more: '',
            notes: [
              {
                path: 'wiki/old.md',
                title: 'Previous vault note',
                modified: '2026-10-02T12:00:00Z',
              },
            ],
          })
        : next.promise,
    receipts: () =>
      config.vault === '/h/vault'
        ? envelope([
            {
              path: 'receipts/old.md',
              summary: 'Previous vault decision',
              receipt: {
                id: 'old',
                inputs: {},
                outputs: {},
                decisions: [],
                started: '2026-10-02T12:00:00Z',
                status: 'ok',
              },
            },
          ])
        : failure('vault not readable'),
  });
  const byTestId = await renderWithMesa(<App />, bridge, fakePlatform({ folder: '/h/unreadable' }));
  await openProject(byTestId);
  await openTab('vault');
  expect(document.body.textContent).toContain('Previous vault note');
  expect(document.body.textContent).toContain('Previous vault decision');
  await click(byTestId('open-settings')[0]);
  await click(
    [...document.querySelectorAll('button')].find((button) =>
      button.textContent?.includes('Change folder'),
    ),
  );
  expect(document.body.textContent).not.toContain('Previous vault note');
  expect(document.body.textContent).not.toContain('Previous vault decision');
  await act(async () => next.resolve(failure('vault not readable')));
  expect(document.body.textContent).toContain('vault not readable');
  expect(document.body.textContent).not.toContain('Previous vault note');
  expect(document.body.textContent).not.toContain('Previous vault decision');
});
