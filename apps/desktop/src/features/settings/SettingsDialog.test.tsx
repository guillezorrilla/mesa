// @vitest-environment happy-dom
import type { Config, DoctorReport, ProjectRow } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import {
  choose,
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  fill,
  PROJECTS,
  pick,
  toasts,
} from '@/lib/testing';
import { renderSettings } from './settingsFixture';

const base = async () =>
  ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
const doctor: DoctorReport = {
  healthy: true,
  summary: 'ready',
  checks: [
    { name: 'claude', ok: true, status: 'ok', version: '2.1.282', hint: '' },
    { name: 'codex', ok: false, status: 'warn', hint: 'not found' },
  ],
};
const render = (
  bridge: Parameters<typeof renderSettings>[0],
  category?: 'git',
  platform = fakePlatform(),
) => renderSettings(bridge, { category, doctor }, platform);
const nav = (label: string) =>
  [
    ...document.querySelectorAll<HTMLButtonElement>('[aria-label="Settings categories"] button'),
  ].find((button) => button.textContent === label);
const sets = (calls: string[][]) =>
  calls.filter((args) => args[2] === 'set').map((args) => args.slice(-2));
const type = async (id: string, text: string) => {
  const field = document.getElementById(id) as HTMLInputElement | HTMLTextAreaElement;
  await act(async () => {
    const proto = field instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(proto.prototype, 'value')?.set?.call(field, text);
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () => field.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));
};

test('the window lists the setting categories and saves the default coding agent, claude by default', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  expect(
    [...document.querySelectorAll('[aria-label="Settings categories"] > div > button')].map(
      (button) => button.textContent,
    ),
  ).toEqual([
    'General',
    'Organization',
    'Sessions',
    'Terminal',
    'Files',
    'Git & Worktrees',
    'Projects',
    'Notifications',
    'Coding Agents',
    'Connections',
    'Machines',
    'Phone',
    'Sharing',
    'Company library',
    'Smarter decisions',
    'Advanced',
  ]);
  await click(nav('Sessions'));
  const agent = document.getElementById('default-agent') as HTMLSelectElement;
  expect(agent.value).toBe('claude');
  await choose(agent, 'codex');
  expect(sets(calls)).toEqual([['defaultAgent', '"codex"']]);
});

test('Sessions picks Terminal or Chat for new sessions and for bots', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Sessions'));
  const view = (label: string, name: string) =>
    [...document.querySelectorAll<HTMLElement>(`[aria-label="${label}"] [role="radio"]`)].find(
      (each) => each.textContent === name,
    );
  expect(view('New sessions open in', 'Terminal')?.getAttribute('aria-checked')).toBe('true');
  expect(view('Bots open in', 'Chat')?.getAttribute('aria-checked')).toBe('true');
  await click(view('New sessions open in', 'Chat'));
  await click(view('Bots open in', 'Terminal'));
  expect(sets(calls)).toEqual([
    ['terminal.sessionView', '"structured"'],
    ['sessions.botView', '"terminal"'],
  ]);
});

test('Sessions says where a first message goes for a name, and turns naming off', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Sessions'));
  const toggle = document.getElementById('sessions-auto-name');
  expect(toggle?.getAttribute('aria-checked')).toBe('true');
  expect(toggle?.closest('[data-setting-row]')?.textContent).toContain('to its agent');
  await click(toggle ?? undefined);
  expect(sets(calls)).toEqual([['sessions.autoName', 'false']]);
});

test('Coding Agents has Poll usage first for Claude Code and Codex, on by default, saved to usage.polling', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Coding Agents'));
  for (const agent of ['claude', 'codex']) {
    const toggle = document.getElementById(`usage-polling-${agent}`);
    expect(toggle?.getAttribute('aria-checked')).toBe('true');
    await click(toggle ?? undefined);
  }
  expect(document.getElementById('usage-polling-antigravity')).toBeNull();
  expect(sets(calls)).toEqual([
    ['usage.polling.claude', '"off"'],
    ['usage.polling.codex', '"off"'],
  ]);
});

test('Sessions has the status line cost toggle, off by default, saved to sessions.statusLineCost', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Sessions'));
  const toggle = document.getElementById('sessions-status-line-cost');
  expect(toggle?.getAttribute('aria-checked')).toBe('false');
  await click(toggle ?? undefined);
  expect(sets(calls)).toEqual([['sessions.statusLineCost', 'true']]);
});

test('Sessions has the coordinators allow toggle, off by default, saved to sessions.coordinatorAllows', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Sessions'));
  expect(document.body.textContent).toContain(
    "Let coordinators allow their workers' permission prompts",
  );
  const toggle = document.getElementById('sessions-coordinator-allows');
  expect(toggle?.getAttribute('aria-checked')).toBe('false');
  await click(toggle ?? undefined);
  expect(sets(calls)).toEqual([['sessions.coordinatorAllows', 'true']]);
});

test('Sessions has the agent guidelines toggle, on by default, saved to sessions.guidelines', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Sessions'));
  const toggle = document.getElementById('sessions-guidelines');
  expect(toggle?.getAttribute('aria-checked')).toBe('true');
  await click(toggle ?? undefined);
  expect(sets(calls)).toEqual([['sessions.guidelines', 'false']]);
});

test('Phone has the push setting, when away by default, and the away minutes, 5 by default', async () => {
  const { bridge, calls } = fakeBridge({
    'config set': () => envelope({}),
    'phone status': () => envelope({ paired: false }),
  });
  await render(bridge);
  await click(nav('Phone'));
  const push = document.getElementById('phone-push') as HTMLSelectElement;
  expect(push.value).toBe('away');
  expect([...push.options].map((option) => option.text)).toEqual(['When away', 'Always', 'Never']);
  const away = document.getElementById('phone-away-after') as HTMLSelectElement;
  expect(away.value).toBe('5');
  await choose(push, 'always');
  await choose(away, '15');
  expect(sets(calls)).toEqual([
    ['phone.push', '"always"'],
    ['phone.awayAfter', '15'],
  ]);
});

test('Phone sends a test push, and keeps an away time set from the CLI', async () => {
  const config = { ...(await base()), phone: { push: 'away' as const, awayAfter: 7 } };
  const { bridge, calls } = fakeBridge({
    config: () => envelope(config),
    'phone status': () => envelope({ paired: true, pairingId: 'pairing-0000000001' }),
    'phone push-test': () => envelope({ pairingId: 'pairing-0000000001', sent: true }),
  });
  const byTestId = await render(bridge);
  await click(nav('Phone'));
  expect((document.getElementById('phone-away-after') as HTMLSelectElement).value).toBe('7');
  await click(
    [...document.querySelectorAll('button')].find((b) => b.textContent === 'Send test push'),
  );
  expect(calls.some((args) => args[1] === 'phone' && args[2] === 'push-test')).toBe(true);
  expect(toasts(byTestId)).toEqual([['confirmation', 'Sent a test push to your phone']]);
});

test('Sessions has the keep awake select, off by default, saved to sessions.keepAwake', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Sessions'));
  const select = document.getElementById('sessions-keep-awake') as HTMLSelectElement;
  expect(select.value).toBe('off');
  expect([...select.options].map((option) => option.text)).toEqual([
    'Off',
    'On',
    'While agents work',
  ]);
  await choose(select, 'working');
  expect(sets(calls)).toEqual([['sessions.keepAwake', '"working"']]);
});

test('Sessions has the hold child reports select, 2 min by default, saved to sessions.reportHoldSeconds', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Sessions'));
  const select = document.getElementById('sessions-report-hold') as HTMLSelectElement;
  expect(select.value).toBe('120');
  expect([...select.options].map((option) => option.text)).toEqual([
    'Off',
    '1 min',
    '2 min',
    '5 min',
  ]);
  await choose(select, '300');
  expect(sets(calls)).toEqual([['sessions.reportHoldSeconds', '300']]);
});

test('General has the vault capture toggle, on by default, saved to vault.capture', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  const toggle = document.getElementById('vault-capture');
  expect(toggle?.getAttribute('aria-checked')).toBe('true');
  await click(toggle ?? undefined);
  expect(sets(calls)).toEqual([['vault.capture', 'false']]);
});

test('search finds a row in any category and hides the sections without a match', async () => {
  await render(fakeBridge().bridge);
  const search = document.querySelector<HTMLInputElement>('[aria-label="Search settings"]');
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(search, 'vim');
    search?.dispatchEvent(new Event('input', { bubbles: true }));
  });
  const shown = [...document.querySelectorAll<HTMLElement>('[data-setting-row]')].filter(
    (row) => !row.hidden,
  );
  expect(shown.map((row) => row.querySelector('label')?.textContent)).toEqual(['Vim keys']);
  const empty = document.querySelector('[data-empty]');
  expect(empty?.textContent).toBe('No settings match.');
});

test('Files offers the editors of this Mac, and opens files in one only once it is chosen', async () => {
  const { bridge, calls } = fakeBridge({
    'config set': () => envelope({}),
    'files editors': () =>
      envelope({ editors: [{ id: 'zed', name: 'Zed', argv: ['/opt/zed', '{file}:{line}'] }] }),
  });
  await render(bridge);
  await click(nav('Files'));
  const places = [
    ...document.querySelectorAll<HTMLButtonElement>('[aria-label="Open files in"] button'),
  ];
  expect(places.map((place) => place.disabled)).toEqual([true, true]);
  const editors = () => [
    ...document.querySelectorAll<HTMLElement>('[aria-label="My editor"] button'),
  ];
  expect(editors().map((editor) => editor.textContent)).toEqual(['Zed', 'Other']);
  await click(editors()[0]);
  await click(editors()[1]);
  await type('editor-external', 'code {file}');
  expect(document.querySelector('[role="alert"]')?.textContent).toBe(
    'Enter a JSON array of argument strings.',
  );
  await choose(document.getElementById('editor-tab-size') ?? undefined, '4');
  expect(sets(calls)).toEqual([
    ['editor.external', '["/opt/zed","{file}:{line}"]'],
    ['editor.tabSize', '4'],
  ]);
});

test('worktree settings save whole, so clearing the base removes it and custom needs its folder', async () => {
  const config = await base();
  const withBase = { ...config, worktrees: { ...config.worktrees, base: 'main' } };
  const { bridge, calls } = fakeBridge({
    config: () => envelope(withBase),
    'config set': () => envelope({}),
  });
  await render(bridge, 'git');
  await type('worktree-base', '');
  await choose(document.getElementById('worktree-location') ?? undefined, 'custom');
  expect(sets(calls)).toHaveLength(1);
  await type('worktree-root', '/h/worktrees');
  const [cleared, custom] = sets(calls).map(([, value]) => JSON.parse(value ?? '{}'));
  expect(cleared).toEqual({ ...withBase.worktrees, base: undefined });
  expect('base' in cleared).toBe(false);
  expect(custom).toMatchObject({ location: 'custom', customRoot: '/h/worktrees' });
});

test('the carry row takes ignored files as well as folders', async () => {
  const config = await base();
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge, 'git');
  const field = document.getElementById('worktree-carry') as HTMLInputElement;
  expect(field.closest('[data-setting-row]')?.textContent).toContain('Ignored files and folders');
  await type('worktree-carry', '.env, node_modules');
  expect(sets(calls).map(([path, value]) => [path, JSON.parse(value ?? '{}')])).toEqual([
    ['worktrees', { ...config.worktrees, carry: ['.env', 'node_modules'] }],
  ]);
});

test('Run setup chooses before or beside the agent, saved with the other worktree settings', async () => {
  const config = await base();
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge, 'git');
  const field = document.getElementById('worktree-setup-while') as HTMLSelectElement;
  expect(field.value).toBe('block');
  await choose(field, 'parallel');
  expect(sets(calls).map(([path, value]) => [path, JSON.parse(value ?? '{}')])).toEqual([
    ['worktrees', { ...config.worktrees, setupWhile: 'parallel' }],
  ]);
});

test('profile scripts say they are one executable and its arguments, run without a shell', async () => {
  await render(fakeBridge().bridge, 'git');
  for (const id of ['worktree-setup', 'worktree-teardown']) {
    const field = document.getElementById(id) as HTMLTextAreaElement;
    expect(field.closest('[data-setting-row]')?.textContent).toContain(
      'The executable and its arguments, one per line; runs without a shell.',
    );
  }
  expect((document.getElementById('worktree-setup') as HTMLTextAreaElement).placeholder).toBe(
    'pnpm\ninstall',
  );
});

test('a profile script written as one command string saves, and its warning stays as an alert', async () => {
  const warning =
    'worktrees.setup: the list is argv, run without a shell, so "node --test test/" is one program name; write it as [node, --test, test/]';
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({ warning }) });
  const byTestId = await render(bridge, 'git');
  await type('worktree-setup', 'node --test test/');
  expect(sets(calls).map(([path, value]) => [path, JSON.parse(value ?? '{}').setup])).toEqual([
    ['worktrees', ['node --test test/']],
  ]);
  expect(toasts(byTestId)).toEqual([['alert', warning]]);
});

test('Git & Worktrees has Delete branch by default under Cleanup, off until switched on', async () => {
  const config = await base();
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge, 'git');
  const cleanup = document.querySelector('section[aria-label="Cleanup"]');
  expect(cleanup?.textContent).toContain('Delete branch by default');
  const toggle = cleanup?.querySelector<HTMLElement>('#worktree-delete-branch');
  expect(toggle?.getAttribute('aria-checked')).toBe('false');
  await click(toggle ?? undefined);
  expect(sets(calls).map(([path, value]) => [path, JSON.parse(value ?? '{}')])).toEqual([
    ['worktrees', { ...config.worktrees, deleteBranch: true }],
  ]);
});

test('session hooks show each agent and install; agents show what Doctor found', async () => {
  const { bridge, calls } = fakeBridge({
    'hooks install': () => envelope({ changed: true, receipt: null }),
  });
  const byTestId = await render(bridge);
  await click(nav('Notifications'));
  const panel = () => byTestId('settings')[0]?.textContent ?? '';
  expect(panel()).toContain('Claude Code: installed');
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (button) => button.textContent === 'Reinstall',
    ),
  );
  expect(calls.some((args) => args[1] === 'hooks' && args[2] === 'install')).toBe(true);
  await click(nav('Coding Agents'));
  expect(panel()).toContain('Claude CodeInstalled · 2.1.282');
  expect(panel()).toContain('CodexNot installed');
});

test('Clear notification center shows the unread count and clears after a confirmation', async () => {
  const notice = {
    session: 'aaaaaaaa',
    kind: 'finished',
    title: 'Session turn finished',
    target: { kind: 'session', id: 'aaaaaaaa' },
  };
  let cleared = false;
  const { bridge, calls } = fakeBridge({
    notifications: () =>
      envelope(
        cleared
          ? []
          : [
              { ...notice, id: 'a', at: '2026-09-23T09:00:00.000Z', read: false },
              { ...notice, id: 'b', at: '2026-09-23T08:00:00.000Z', read: true },
            ],
      ),
    'notifications clear --all': () => {
      cleared = true;
      return envelope({ count: 2 });
    },
  });
  const byTestId = await render(bridge);
  await click(nav('Notifications'));
  const row = () =>
    [...document.querySelectorAll<HTMLElement>('[data-setting-row]')].find((item) =>
      item.textContent?.startsWith('Clear notification center'),
    );
  expect(row()?.textContent).toContain('1 unread');
  await click(row()?.querySelector('button') ?? undefined);
  expect(calls.some((args) => args[2] === 'clear')).toBe(false);
  await click(byTestId('confirm-clear-notifications')[0]);
  expect(calls.filter((args) => args[2] === 'clear')).toEqual([
    ['--json', 'notifications', 'clear', '--all'],
  ]);
  expect(row()?.textContent).toContain('0 unread');
});

test('appearance has diff and file tree size sliders from 10 to 20 that save their paths', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  for (const [id, path, value] of [
    ['appearance-diff-size', 'appearance.diffFontSize', '13'],
    ['appearance-tree-size', 'appearance.fileTreeFontSize', '14'],
  ] as const) {
    const slider = document.getElementById(id) as HTMLInputElement;
    expect([slider.min, slider.max, slider.value]).toEqual(['10', '20', value]);
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(slider, '16');
      slider.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await act(async () => slider.dispatchEvent(new PointerEvent('pointerup', { bubbles: true })));
    expect(sets(calls).at(-1)).toEqual([path, '16']);
  }
});

test('Notifications has the visual alert toggle, on by default, and saves it off', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Notifications'));
  const toggle = document.getElementById('notifications-visual-alert');
  expect(toggle?.closest('[data-setting-row]')?.textContent).toContain('Visual alert');
  expect(toggle?.getAttribute('aria-checked')).toBe('true');
  await click(toggle ?? undefined);
  expect(sets(calls)).toEqual([['notifications.visualAlert', 'false']]);
});

test('Coding Agents has a launch section per agent, dangerous rows in red, each on native config until set', async () => {
  const set = {
    ...(await base()),
    agents: {
      claude: {},
      codex: { sandbox: 'danger-full-access' as const, bypass: true },
      antigravity: {},
    },
  };
  const { bridge, calls } = fakeBridge({
    config: () => envelope(set),
    'config set': () => envelope({}),
  });
  await render(bridge);
  await click(nav('Coding Agents'));
  const rows = (section: string) =>
    [...document.querySelectorAll(`#settings-${section} [data-setting-row]`)].map((row) => [
      row.querySelector('label')?.textContent,
      row.querySelector('label')?.classList.contains('text-destructive'),
    ]);
  expect(rows('claude')).toEqual([
    ['Poll usage', false],
    ['Skip permissions', true],
  ]);
  expect(rows('codex')).toEqual([
    ['Poll usage', false],
    ['Approval policy', false],
    ['Sandbox', true],
    ['Bypass approvals and sandbox', true],
  ]);
  expect(rows('antigravity')).toEqual([
    ['Skip permissions', true],
    ['Mode', false],
    ['Sandbox', false],
  ]);
  // A red row warns in its description; the others do not.
  for (const row of document.querySelectorAll(
    ['claude', 'codex', 'antigravity'].map((id) => `#settings-${id} [data-setting-row]`).join(),
  )) {
    const red = row.querySelector('label')?.classList.contains('text-destructive');
    if (red) expect(row.querySelector('p')?.textContent).toContain('Danger:');
    else expect(row.querySelector('p')?.textContent).not.toMatch(/^Danger:/);
  }
  const select = (id: string) => document.getElementById(id) as HTMLSelectElement;
  expect(select('launch-claude-skipPermissions').value).toBe('');
  expect(select('launch-claude-skipPermissions').options[0]?.textContent).toBe('Use native config');
  expect(select('launch-codex-sandbox').value).toBe('danger-full-access');
  expect(select('launch-codex-bypass').value).toBe('on');

  await choose(select('launch-claude-skipPermissions'), 'on');
  await choose(select('launch-antigravity-mode'), 'accept-edits');
  await choose(select('launch-codex-sandbox'), '');
  await choose(select('launch-codex-approvalPolicy'), 'never');
  expect(sets(calls)).toEqual([
    ['agents.claude', '{"skipPermissions":true}'],
    ['agents.antigravity', '{"mode":"accept-edits"}'],
    ['agents.codex', '{"bypass":true}'],
    ['agents.codex', '{"sandbox":"danger-full-access","bypass":true,"approvalPolicy":"never"}'],
  ]);
});

test('Terminal has the message actions toggle, on by default, and saves it off', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Terminal'));
  const toggle = document.getElementById('message-actions');
  expect(toggle?.closest('[data-setting-row]')?.textContent).toContain('Message Actions');
  expect(toggle?.getAttribute('aria-checked')).toBe('true');
  await click(toggle ?? undefined);
  expect(sets(calls)).toEqual([['terminal.messageActions', 'false']]);
});

test('Terminal opens web links in Mesa by default and saves the default browser', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  await render(bridge);
  await click(nav('Terminal'));
  const links = document.getElementById('web-links') as HTMLSelectElement;
  expect(links.closest('[data-setting-row]')?.textContent).toContain('Open web links in');
  expect(links.value).toBe('mesa');
  await choose(links, 'default');
  expect(sets(calls)).toEqual([['terminal.webLinks', '"default"']]);
});

test('Projects picks a project and edits its overrides, each row naming the profile value it inherits', async () => {
  const config = await base();
  const profile = {
    ...config,
    worktrees: { ...config.worktrees, base: 'main', fetch: true, setup: ['pnpm', 'install'] },
  };
  const [cove, tide] = PROJECTS as [ProjectRow, ProjectRow];
  const projects: ProjectRow[] = [
    { ...cove, overrides: { worktrees: { fetch: false, sparseDirectories: ['apps/web'] } } },
    { ...tide, name: 'reef', exists: true, overrides: { terminal: { theme: 'dark' } } },
  ];
  const { bridge, calls } = fakeBridge({
    config: () => envelope(profile),
    projects: () => envelope(projects),
    'projects set': () => envelope({ receipt: null }),
  });
  await render(bridge);
  await click(nav('Projects'));
  const row = (id: string) => document.getElementById(id)?.closest('[data-setting-row]');
  const field = (id: string) => document.getElementById(id) as HTMLInputElement;
  expect(field('project-settings-project').textContent).toBe('lantern-cove');
  expect(row('project-worktree-base')?.textContent).toContain('Profile: main');
  expect(row('project-worktree-fetch')?.textContent).toContain('Profile: on');
  expect(row('project-worktree-setup-mode')?.textContent).toContain('Profile: pnpm, install');
  expect(row('project-worktree-setup-mode')?.textContent).toContain(
    'The executable and its arguments, one per line; runs without a shell.',
  );
  expect(field('project-worktree-setup-mode').value).toBe('inherit');
  expect(document.getElementById('project-worktree-setup')).toBeNull();
  expect(row('project-worktree-sparse')?.textContent).toContain('Profile: everything');
  expect(row('project-terminal-theme')?.textContent).toContain('Profile: Follow interface theme');
  expect(field('project-worktree-fetch').value).toBe('false');
  expect(field('project-worktree-sparse').value).toBe('apps/web');
  expect(field('project-worktree-base').value).toBe('');

  await type('project-worktree-base', 'develop');
  await choose(field('project-worktree-fetch'), '');
  await type('project-worktree-sparse', '');
  await choose(field('project-worktree-teardown-mode'), 'custom');
  expect(field('project-worktree-teardown').placeholder).toBe('pnpm\ninstall');
  await type('project-worktree-teardown', 'make\nclean');
  // None is an empty list, so the profile's setup does not run either; it differs from inherit.
  await choose(field('project-worktree-setup-mode'), 'none');
  await choose(field('project-terminal-theme'), 'mesa-light');
  const projectSets = () =>
    calls
      .filter((args) => args[1] === 'projects' && args[2] === 'set')
      .map((args) => args.slice(3));
  expect(projectSets()).toEqual([
    ['--', 'lantern-cove', 'worktrees.base', '"develop"'],
    ['--unset', '--', 'lantern-cove', 'worktrees.fetch'],
    ['--unset', '--', 'lantern-cove', 'worktrees.sparseDirectories'],
    ['--', 'lantern-cove', 'worktrees.teardown', '["make","clean"]'],
    ['--', 'lantern-cove', 'worktrees.setup', '[]'],
    ['--', 'lantern-cove', 'terminal.theme', '"mesa-light"'],
  ]);

  await pick(field('project-settings-project'), 'reef');
  // The old `dark` names Mesa Dark.
  expect(field('project-terminal-theme').value).toBe('mesa-dark');
  expect(
    [...(field('project-terminal-theme') as unknown as HTMLSelectElement).options].map(
      (option) => option.value,
    ),
  ).not.toContain('custom');
  expect(field('project-worktree-sparse').value).toBe('');
  await choose(field('project-terminal-theme'), '');
  expect(projectSets().at(-1)).toEqual(['--unset', '--', 'reef', 'terminal.theme']);
});

test('Projects saves the check command, and emptied, the project has none', async () => {
  const [cove] = PROJECTS as [ProjectRow];
  const { bridge, calls } = fakeBridge({
    projects: () => envelope([{ ...cove, overrides: { check: 'pnpm verify' } }]),
    'projects set': () => envelope({ receipt: null }),
  });
  await render(bridge);
  await click(nav('Projects'));
  const field = document.getElementById('project-check-command') as HTMLInputElement;
  expect(field.value).toBe('pnpm verify');
  expect(field.closest('[data-setting-row]')?.textContent).toContain('Check command');
  await type('project-check-command', 'make test');
  await type('project-check-command', '');
  expect(
    calls.filter((args) => args[1] === 'projects' && args[2] === 'set').map((a) => a.slice(3)),
  ).toEqual([
    ['--', 'lantern-cove', 'check', '"make test"'],
    ['--unset', '--', 'lantern-cove', 'check'],
  ]);
});

test("Projects saves the commit message recipe override, and emptied, the profile's applies again", async () => {
  const [cove] = PROJECTS as [ProjectRow];
  const projects: ProjectRow[] = [
    { ...cove, overrides: { git: { commitMessageRecipe: 'One line: {stagedFiles}' } } },
  ];
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(projects),
    'projects set': () => envelope({ receipt: null }),
  });
  await render(bridge);
  await click(nav('Projects'));
  const recipe = document.getElementById('project-commit-recipe') as HTMLTextAreaElement;
  expect(recipe.value).toBe('One line: {stagedFiles}');
  expect(recipe.placeholder).toBe((await base()).git.commitMessageRecipe);
  expect(recipe.closest('[data-setting-row]')?.textContent).toContain(
    'Mesa fills {stagedPatch}, {stagedFiles}, {branch}, {recentCommits}.',
  );
  const prRecipe = document.getElementById('project-pr-recipe') as HTMLTextAreaElement;
  expect(prRecipe.value).toBe('');
  expect(prRecipe.placeholder).toBe((await base()).git.pullRequestRecipe);
  expect(prRecipe.closest('[data-setting-row]')?.textContent).toContain(
    'Mesa fills {branchPatch}, {commits}, {branch}, {base}.',
  );
  await type('project-commit-recipe', 'Summarise: {stagedFiles}');
  await type('project-commit-recipe', '  ');
  expect(calls.filter((args) => args[1] === 'projects' && args[2] === 'set')).toEqual([
    [
      '--json',
      'projects',
      'set',
      '--',
      'lantern-cove',
      'git.commitMessageRecipe',
      '"Summarise: {stagedFiles}"',
    ],
    ['--json', 'projects', 'set', '--unset', '--', 'lantern-cove', 'git.commitMessageRecipe'],
  ]);
});

test("Projects shows a repository's unapproved scripts exactly and approves them through projects trust", async () => {
  const [cove] = PROJECTS as [ProjectRow];
  const setup = ['/usr/bin/make', 'set up'];
  let projects: ProjectRow[] = [
    {
      ...cove,
      overrides: { worktrees: { setup } },
      unapproved: {
        setup: { argv: setup, fingerprint: 'a'.repeat(64) },
        check: { argv: ['/bin/sh', '-c', 'pnpm verify'], fingerprint: 'b'.repeat(64) },
      },
    },
  ];
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(projects),
    'projects trust': () => {
      projects = [{ ...cove, overrides: { worktrees: { setup } }, unapproved: {} }];
      return envelope({ project: 'lantern-cove', setup, receipt: null });
    },
  });
  const byTestId = await render(bridge);
  await click(nav('Projects'));
  const review = [...document.querySelectorAll('button')].find((b) => b.textContent === 'Review');
  expect(review?.closest('[data-setting-row]')?.textContent).toContain(
    'Scripts waiting for approval',
  );
  await click(review);
  const shown = [...(byTestId('approve-scripts')[0]?.querySelectorAll('pre') ?? [])];
  expect(shown.map((pre) => [pre.previousElementSibling?.textContent, pre.textContent])).toEqual([
    ['Bootstrap', '"/usr/bin/make" "set up"'],
    ['Check', '"/bin/sh" "-c" "pnpm verify"'],
  ]);
  await click(byTestId('approve-scripts-submit')[0]);
  // The fingerprint of the argv the dialog showed, so trust refuses a mesa.yaml changed meanwhile.
  expect(calls).toContainEqual([
    '--json',
    'projects',
    'trust',
    '--expect',
    'a'.repeat(64),
    '--expect',
    'b'.repeat(64),
    '--',
    'lantern-cove',
  ]);
  expect(byTestId('approve-scripts')).toHaveLength(0);
  expect(document.body.textContent).not.toContain('Scripts waiting for approval');
});

test('Notifications has the PR events toggle, saved to sessions.prEvents, and shows the gh state', async () => {
  const { bridge, calls } = fakeBridge({
    'config set': () => envelope({}),
    'pr-events': () =>
      envelope({
        enabled: false,
        gh: { state: 'unauthenticated', version: 'gh version 2.test' },
        events: [],
        problems: [],
      }),
  });
  await render(bridge);
  await click(nav('Notifications'));
  const toggle = document.getElementById('sessions-pr-events');
  expect(toggle?.getAttribute('aria-checked')).toBe('false');
  const row = toggle?.closest<HTMLElement>('[data-setting-row]');
  expect(row?.textContent).toContain('Send PR events to sessions');
  expect(row?.textContent).toContain('gh: not logged in, run gh auth login');
  await click(toggle ?? undefined);
  expect(sets(calls)).toEqual([['sessions.prEvents', 'true']]);
});

test('Notifications has the child reports toggle, on by default, saved to sessions.childReports, with the waiting count', async () => {
  const { bridge, calls } = fakeBridge({
    'config set': () => envelope({}),
    reports: () => envelope({ enabled: true, reports: [{ id: 'r1' }, { id: 'r2' }] }),
  });
  await render(bridge);
  await click(nav('Notifications'));
  const toggle = document.getElementById('sessions-child-reports');
  expect(toggle?.getAttribute('aria-checked')).toBe('true');
  const row = toggle?.closest<HTMLElement>('[data-setting-row]');
  expect(row?.textContent).toContain('Send child reports to parents');
  expect(row?.textContent).toContain('2 waiting');
  await click(toggle ?? undefined);
  expect(sets(calls)).toEqual([['sessions.childReports', 'false']]);
});

test('General changes the shared vault with the native folder picker and reloads its path', async () => {
  let config = await base();
  const { bridge, calls } = fakeBridge({
    config: () => envelope(config),
    'config set': (args) => {
      config = { ...config, vault: JSON.parse(args.at(-1) ?? 'null') };
      return envelope({ path: 'vault', value: config.vault, receipt: null });
    },
  });
  await render(bridge, undefined, fakePlatform({ folder: '/h/another vault' }));
  expect(document.getElementById('settings-vault')?.textContent).toContain('/h/vault');
  await click(
    [...document.querySelectorAll('button')].find((button) =>
      button.textContent?.includes('Change folder'),
    ),
  );
  expect(sets(calls)).toEqual([['vault', '"/h/another vault"']]);
  expect(document.getElementById('settings-vault')?.textContent).toContain('/h/another vault');
  expect(calls.some((args) => args[1] === 'vault' && args[2] === 'init')).toBe(false);
});

test('cancelling the vault picker, selecting the same folder, or a failed save keeps the current vault', async () => {
  for (const folder of [null, '/h/vault', '/h/refused']) {
    const { bridge, calls } = fakeBridge({ 'config set': () => failure('cannot write config') });
    const byTestId = await render(bridge, undefined, fakePlatform({ folder }));
    await click(
      [...document.querySelectorAll('button')].find((button) =>
        button.textContent?.includes('Change folder'),
      ),
    );
    expect(sets(calls)).toHaveLength(folder === '/h/refused' ? 1 : 0);
    expect(document.getElementById('settings-vault')?.textContent).toContain('/h/vault');
    expect(
      byTestId('toast')
        .map((node) => node.textContent)
        .join(),
    ).toContain(folder === '/h/refused' ? 'cannot write config' : '');
  }
});

test('Status bar previews the chips and saves its switch, layout, percent and hidden agents', async () => {
  const { bridge, calls } = fakeBridge({
    'config set': () => envelope({}),
    'usage limits': () =>
      envelope({
        agents: [
          {
            agent: 'codex',
            name: 'Codex',
            at: new Date().toISOString(),
            limits: [{ label: '5-hour limit', kind: '5h', window: '5-hour', percent: 47 }],
            tightest: { label: '5-hour limit', kind: '5h', window: '5-hour', percent: 47 },
          },
        ],
      }),
  });
  await render(bridge);
  const section = document.querySelector('[aria-label="Status bar"]');
  expect(section?.querySelector('[data-testid="status-bar-preview"]')?.textContent).toBe('47%');
  await click(section?.querySelector<HTMLElement>('#appearance-status-bar') ?? undefined);
  await click(section?.querySelector<HTMLElement>('[role="radio"][value="detailed"]') ?? undefined);
  await click(
    section?.querySelector<HTMLElement>('[role="radio"][value="remaining"]') ?? undefined,
  );
  await click(
    [...(section?.querySelectorAll<HTMLButtonElement>('button[aria-pressed]') ?? [])].find(
      (button) => button.textContent === 'Antigravity CLI',
    ),
  );
  expect(sets(calls)).toEqual([
    ['appearance.statusBar', 'false'],
    ['appearance.statusBarLayout', '"detailed"'],
    ['appearance.statusBarPercent', '"remaining"'],
    ['appearance.statusBarHidden', '["antigravity"]'],
  ]);
});

test('Escape puts a changed text back and keeps the window, then closes it', async () => {
  const { bridge, calls } = fakeBridge({ 'config set': () => envelope({}) });
  const onOpenChange = vi.fn();
  await renderSettings(bridge, { category: 'git', onOpenChange });
  const field = document.querySelector<HTMLInputElement>('[placeholder="e.g. main"]');
  const pressEscape = () =>
    act(async () => {
      field?.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
      );
    });
  await fill(field ?? undefined, 'low-tide');
  await pressEscape();
  expect(field?.value).toBe('');
  expect(onOpenChange).not.toHaveBeenCalled();
  await pressEscape();
  expect(onOpenChange).toHaveBeenCalledWith(false);
  expect(sets(calls)).toEqual([]);
});
