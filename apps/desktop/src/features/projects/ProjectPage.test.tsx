// @vitest-environment happy-dom
import type { ProjectRow } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  click,
  envelope,
  fakeBridge,
  fileListing,
  menuItems,
  PROJECTS,
  press,
  radio,
  renderWithMesa,
} from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';

const [COVE] = PROJECTS as [ProjectRow];
const find = (selector: string) => document.querySelector<HTMLElement>(selector) ?? undefined;
const tabs = () => [
  ...document.querySelectorAll<HTMLButtonElement>('nav[aria-label="lantern-cove tabs"] button'),
];
const openTab = (name: string) => click(tabs().find((tab) => tab.textContent === name));
const shownTab = () => find('nav[aria-label="lantern-cove tabs"] [aria-current="page"]');
const filter = (screen: string) => document.querySelector<HTMLSelectElement>(`#${screen}-project`);
/** Picks `label` in the menu `trigger` opens. */
const fromMenu = async (trigger: HTMLElement | undefined, label: string) => {
  await click(trigger);
  await click(menuItems().find((item) => item.textContent === label));
};
const pageMenu = () => find('[data-testid="project-menu"]');

/** The app on lantern-cove's page, opened by its name in the sidebar. */
const openPage = async (replies: Parameters<typeof fakeBridge>[0] = {}) => {
  const { bridge, calls } = fakeBridge({ projects: () => envelope(PROJECTS), ...replies });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('sidebar-project')[0]);
  return { byTestId, calls };
};

beforeEach(() => localStorage.clear());

test('a project name in the sidebar opens its page: no Impact or Tickets tab, and Add context opens Context', async () => {
  const { byTestId } = await openPage();
  expect(byTestId('project-workspace')).toHaveLength(1);
  expect(tabs().map((tab) => tab.textContent)).toEqual([
    'overview',
    'Context',
    'git',
    'files',
    'settings',
  ]);
  await fromMenu(pageMenu(), 'Add context');
  expect(shownTab()?.textContent).toBe('Context');
  for (const part of ['Sources', 'Add context', 'Project notes'])
    expect(find(`[data-testid="import-tab"] [aria-label="${part}"]`)).toBeDefined();

  // Asked for again from the sidebar, with another tab open since.
  await openTab('git');
  await fromMenu(find('[aria-label="Actions for lantern-cove"]'), 'Add context');
  expect(shownTab()?.textContent).toBe('Context');
});

test('Reviews, Vault and Automations open narrowed to the project, and again after another pick', async () => {
  const { byTestId, calls } = await openPage({
    'vault list': () => envelope({ vault: '/h/vault', total: 0, items: [] }),
  });
  await click(byTestId('project-reviews-link')[0]);
  expect(filter('reviews')?.value).toBe('lantern-cove');
  expect(calls).toContainEqual(['--json', 'prs', '--project', 'lantern-cove', '--done']);

  await fromMenu(find('[aria-label="Actions for lantern-cove"]'), 'Vault');
  expect(byTestId('vault-panel')).toHaveLength(1);
  expect(byTestId('vault-overview')).toHaveLength(1);

  const automations = () =>
    fromMenu(find('[aria-label="Actions for lantern-cove"]'), 'Automations');
  await automations();
  expect(filter('automations')?.value).toBe('lantern-cove');
  await click(byTestId('nav-automations')[0]);
  expect(filter('automations')?.value).toBe('');
  await automations();
  expect(filter('automations')?.value).toBe('lantern-cove');
});

test('Settings opens one part at a time, and folding an unsaved document asks first', async () => {
  const path = '/src/lantern-cove/AGENTS.md';
  const { byTestId } = await openPage({
    'instructions list': () =>
      envelope([
        {
          id: path,
          path,
          name: 'AGENTS.md',
          scope: 'project',
          providers: ['codex'],
          writable: true,
        },
      ]),
    'instructions read': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: '/src/lantern-cove', registered: false },
        path: 'AGENTS.md',
        text: '# Harbour rules\n',
        revision: 'a'.repeat(64),
        lines: 2,
      }),
  });
  await fromMenu(pageMenu(), 'Project settings');
  expect(byTestId('project-settings-instructions')[0]?.textContent).toContain('1 project file');
  await click(byTestId('project-settings-instructions')[0]);
  const editInstructions = async () => {
    await click(find('[data-testid="instructions-workspace"] button.rounded-lg'));
    await (await shownEditor()).type('x');
  };
  await editInstructions();
  await click(byTestId('project-settings-skills')[0]);
  expect(byTestId('file-leave-dialog')).toHaveLength(1);
  expect(byTestId('instructions-workspace')).toHaveLength(1);
  await click(byTestId('confirm-file-leave')[0]);
  expect(byTestId('instructions-workspace')).toHaveLength(0);
  expect(byTestId('skills-workspace')).toHaveLength(1);

  // Discarded on the way to the same tab, the edit is gone and not only unguarded.
  await click(byTestId('project-settings-instructions')[0]);
  await editInstructions();
  await fromMenu(pageMenu(), 'Project settings');
  await click(byTestId('confirm-file-navigation')[0]);
  expect(byTestId('instructions-workspace')).toHaveLength(0);

  await click(byTestId('project-settings-overrides')[0]);
  expect(byTestId('settings')[0]?.textContent).toContain('/src/lantern-cove');
});

test('automatic cleanup is set for the project alone, after showing what goes now', async () => {
  const { byTestId, calls } = await openPage({
    // Off for this project whatever the profile says, which the sweep's own preview would keep to.
    projects: () =>
      envelope([{ ...COVE, overrides: { worktrees: { cleanupAfterDays: 0 } } }, PROJECTS[1]]),
    'worktrees list': () =>
      envelope([{ path: COVE.path, main: true, state: 'ready', branch: 'main', holders: [] }]),
    'worktrees stale': () =>
      envelope({
        project: 'lantern-cove',
        idleDays: 14,
        rows: [
          {
            path: '/h/w/tide',
            branch: 'tide',
            reason: 'merged',
            sizeBytes: 2_000_000_000,
            lastActivity: '2026-09-01T12:00:00Z',
          },
        ],
        totalBytes: 2_000_000_000,
        unknown: 0,
      }),
    'projects set': () => envelope({}),
  });
  await click(radio('14 days'));
  expect(calls).toContainEqual(['--json', 'worktrees', 'stale', '--idle=14', '--', 'lantern-cove']);
  expect(byTestId('cleanup-on')[0]?.textContent).toContain('tide');
  const sets = () => calls.filter((args) => args[2] === 'set');
  expect(sets()).toEqual([]);
  await click(byTestId('cleanup-on-confirm')[0]);
  expect(sets()).toHaveLength(1);
  expect(sets()[0]).toEqual(expect.arrayContaining(['lantern-cove', 'worktrees.cleanupAfterDays']));
});

test('Shift+Cmd+F on any of its tabs goes to Search in its files, with the keyboard in it', async () => {
  await openPage({ 'files list': fileListing(() => []) });
  expect(shownTab()?.textContent).toBe('overview');
  await press(document.activeElement, 'f', { metaKey: true, shiftKey: true });
  expect(shownTab()?.textContent).toBe('files');
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Search in files');
});
