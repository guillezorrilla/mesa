// @vitest-environment happy-dom
import type { ManagedRow } from '@mesa/core';
import { act, useState } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { FileTabsRoot } from '@/features/files/tabs/useFileTabs';
import type { BrowserHost } from '@/lib/bridge/platform';
import {
  click,
  editorConfig,
  envelope,
  fakeBridge,
  fakePlatform,
  fileListing,
  filesFound,
  fill,
  labelled,
  layoutWidth,
  managedRow,
  pointer,
  press,
  renderWithMesa,
  sessionDiff,
} from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';
import { SessionFilesContext } from './files/sessionFiles';
import { useSessionFiles } from './files/useSessionFiles';
import { SidePane } from './SidePane';
import { useSidePane } from './useSidePane';
import { areaOf, useSidePanel } from './useSidePanel';

const NO_CREW = { send: () => {}, stop: () => {}, select: () => {}, setupsOf: () => [] };
const WIDE = window.innerWidth;

beforeEach(() => localStorage.clear());
afterEach(() => resizeWindow(WIDE));

const resizeWindow = (width: number) =>
  act(async () => {
    window.innerWidth = width;
    window.dispatchEvent(new Event('resize'));
  });

let side: ReturnType<typeof useSidePanel>;
let select: (id: string) => void = () => {};
let settle: () => void = () => {};
let toChat: (chat: boolean) => void = () => {};

/** Two sessions of one project, the selected one's composer, and its side pane. */
const Screen = (props: Parameters<typeof Sessions>[0]) => (
  <FileTabsRoot>
    <Sessions {...props} />
  </FileTabsRoot>
);
function Sessions(props: { fill?: boolean; row?: Partial<ManagedRow>; chat?: boolean }) {
  const [selected, setSelected] = useState('aaaaaaaa');
  const [idle, setIdle] = useState(false);
  select = setSelected;
  settle = () => setIdle(true);
  const [chat, setChat] = useState(props.chat);
  toChat = setChat;
  const state = { state: idle ? 'idle' : 'working', confidence: 1, at: 'x', source: 'hook' };
  const rows = [
    managedRow('aaaaaaaa', { lastState: state, ...props.row } as never),
    managedRow('bbbbbbbb'),
  ];
  const row = rows.find(({ id }) => id === selected);
  side = useSidePanel(selected, row?.project ?? '');
  const view = useSidePane({
    row,
    side,
    chat,
    onOpenFile: (target) => void side.files.open(target),
  });
  const files = useSessionFiles({
    rows,
    selectedSession: selected,
    onWebLink: () => {},
    onPreview: () => {},
  });
  return (
    <section data-room>
      <div ref={view.session} inert={view.covers} data-testid="session">
        <textarea data-session-input aria-label="Composer" />
        <button type="button" aria-label="Toggle" onClick={view.button?.toggle} />
      </div>
      <SessionFilesContext value={files}>
        <SidePane
          view={view}
          rows={rows}
          side={side}
          selectedSession={selected}
          crew={NO_CREW}
          fill={props.fill}
        />
      </SessionFilesContext>
    </section>
  );
}

const bridge = () =>
  fakeBridge({
    diff: () => sessionDiff(),
    tasks: () => envelope({ tasks: [] }),
    'review responses': () => envelope({ rows: [], reviews: [], truncated: false }),
    'browser clear': () => envelope({ cleared: true }),
  });
const pane = () => labelled('Side pane') as HTMLElement;
const changes = () => labelled('Session changes') as HTMLElement;
const show = (panel: Parameters<typeof side.show>[0]) => act(async () => side.show(panel));
/** The row's icons by name, the one selected with a star. */
const switched = () =>
  [...document.querySelectorAll<HTMLElement>('[aria-label="Side panels"] button')].map(
    (button) =>
      `${button.getAttribute('aria-label')}${button.getAttribute('aria-selected') === 'true' ? '*' : ''}`,
  );
/** The file area's tab that shows. */
const tabShown = () =>
  document
    .querySelector('[aria-label="Open files"] [role=tab][aria-selected=true]')
    ?.getAttribute('aria-label');
const command = (key: string, shiftKey = true) =>
  act(async () => {
    const target = document.activeElement ?? window;
    target.dispatchEvent(
      new KeyboardEvent('keydown', { key, metaKey: true, shiftKey, bubbles: true }),
    );
  });

test('a terminal that goes on from a share opens with the shared conversation beside it, a chat does not', async () => {
  const shared = { shareFiles: 'aaaaaaaa' } as never;
  await renderWithMesa(<Screen row={shared} chat />, bridge().bridge);
  expect(side.open).toBeUndefined();
  await renderWithMesa(<Screen row={shared} />, bridge().bridge);
  expect(side.open).toBe('shared');
  // Once open, Shared stays available across view changes.
  const shown = () => [...document.querySelectorAll('aside')].at(-1)?.style.display !== 'none';
  expect(shown()).toBe(true);
  await act(async () => toChat(true));
  expect(shown()).toBe(true);
  await act(async () => toChat(false));
  expect(shown()).toBe(true);
  // Closed, it stays closed.
  await act(async () => side.close());
  await act(async () => select('bbbbbbbb'));
  expect(side.open).toBeUndefined();
  await act(async () => select('aaaaaaaa'));
  expect(side.open).toBeUndefined();
});

test("a session's panel stays as it was while another session is selected", async () => {
  const { bridge: mesa, calls } = bridge();
  const reads = () => calls.filter((argv) => argv[1] === 'diff').length;
  await renderWithMesa(<Screen />, mesa);
  await show('diff');
  await press(changes(), 'j');
  const opened = document.querySelector('section[aria-label="notes.txt"]');
  expect(opened).not.toBeNull();
  expect(reads()).toBe(1);

  await act(async () => select('bbbbbbbb'));
  expect(changes().checkVisibility()).toBe(false);
  // Its session finishes its turn while hidden.
  await act(async () => settle());

  await act(async () => select('aaaaaaaa'));
  expect(changes().checkVisibility()).toBe(true);
  // The same panel, still on the file it had open: it was hidden, never closed.
  expect(document.querySelector('section[aria-label="notes.txt"]')).toBe(opened);
  // Shown again, it reads its changes once: the missed state needs no read of its own.
  expect(reads()).toBe(2);
});

test('a hidden Browser hides its native view and shows it again as it was; closing the pane closes the view', async () => {
  // Each native view call, in order: what it did and to which session or URL.
  const log: string[] = [];
  let onLoad: (event: { session: string; url: string }) => void = () => {};
  const base = fakePlatform().browser;
  const browser: BrowserHost = {
    ...base,
    open: async (session, url) => {
      log.push(`open ${url}`);
      onLoad({ session, url });
      return 'browser-test';
    },
    navigate: async (session, url) => onLoad({ session, url }),
    hide: async (session) => void log.push(`hide ${session}`),
    show: async (session) => void log.push(`show ${session}`),
    close: async (session) => void log.push(`close ${session}`),
    onLoad: async (listener) => {
      onLoad = listener;
      return () => {};
    },
  };
  await renderWithMesa(<Screen />, bridge().bridge, fakePlatform({ browser }));
  await act(async () => side.requestBrowser('aaaaaaaa', 'https://tide.test/'));
  expect(log.filter((call) => call.startsWith('open'))).toEqual(['open https://tide.test/']);
  await act(async () => onLoad({ session: 'aaaaaaaa', url: 'https://tide.test/charts' }));

  let mark = log.length;
  await act(async () => select('bbbbbbbb'));
  expect(log.slice(mark)).toEqual(['hide aaaaaaaa']);

  mark = log.length;
  await act(async () => select('aaaaaaaa'));
  // The same view comes back: shown, never opened again on the last page.
  expect(log.slice(mark)).toEqual(['show aaaaaaaa']);

  // Another panel in its place hides it too, and its page is there when it is back.
  mark = log.length;
  await click(labelled('All changes'));
  expect(log.slice(mark)).toEqual(['hide aaaaaaaa']);
  mark = log.length;
  await click(labelled('Browser'));
  expect(log.slice(mark)).toEqual(['show aaaaaaaa']);

  // Put away with its tabs kept, its page only hides.
  mark = log.length;
  await click(labelled('Close file area'));
  expect(log.slice(mark)).toEqual(['hide aaaaaaaa']);
  await show('browser');

  mark = log.length;
  await click(labelled('Close Browser'));
  expect(labelled('Session browser')).toBeUndefined();
  expect(log.slice(mark)).toEqual(['hide aaaaaaaa', 'close aaaaaaaa']);

  // Closed while another panel shows, its view goes too.
  await show('browser');
  await show('diff');
  mark = log.length;
  await click(labelled('Close Browser'));
  expect(log.slice(mark)).toEqual(['close aaaaaaaa']);
});

test('the row selects what the column shows, and opens All changes and Browser as tabs, each as it was', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('git');
  await click(labelled('All changes'));
  // No worker and no Logs stream here, so neither is listed. The tab's button is never selected.
  expect(switched()).toEqual(['Files', 'Search', 'Git*', 'All changes', 'Browser']);
  expect(document.querySelector('[aria-label="Side panels"] [aria-pressed]')).toBeNull();
  expect(tabShown()).toBe('All changes');
  await press(changes(), 'j');
  const opened = document.querySelector('section[aria-label="notes.txt"]');
  await click(labelled('Browser'));
  expect(switched()).toContain('Git*');
  expect(tabShown()).toBe('Browser');
  await fill(labelled('Browser address') as HTMLInputElement, 'https://reef.test');
  await click(labelled('All changes'));
  expect(document.querySelector('section[aria-label="notes.txt"]')).toBe(opened);
  await click(labelled('Browser'));
  expect((labelled('Browser address') as HTMLInputElement).value).toBe('https://reef.test');
});

test('the arrows go through the panels of the column, and a tab closed last gives the keyboard back', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('files');
  labelled('Files')?.focus();
  expect(labelled('Files')?.closest('[role=tablist]')?.getAttribute('aria-orientation')).toBe(
    'horizontal',
  );
  await press(document.activeElement, 'ArrowRight');
  expect(side.open).toBe('search');
  await press(document.activeElement, 'End');
  expect(side.open).toBe('git');
  expect(document.activeElement).toBe(labelled('Git'));
  // Past the last one is what opens as a tab: not a panel of the column.
  await press(document.activeElement, 'ArrowRight');
  expect(side.open).toBe('git');
  expect(labelled('Search')?.tabIndex).toBe(-1);
  await click(labelled('All changes'));
  await click(labelled('Close All changes'));
  expect(side.area).toBe(false);
  expect(document.activeElement).toBe(labelled('Session Git'));
});

test('a file picked in Git shows its changes, open or not, and keeps what was typed in it', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const { bridge: mesa } = fakeBridge({
    config: editorConfig({ autosave: false }),
    'git status': () =>
      envelope({
        branch: 'feat/reef',
        changes: [{ path: 'reef.txt', index: '?', worktree: '?', conflicted: false }],
        operation: null,
      }),
    'files read': (args) =>
      args.includes('--head')
        ? envelope({ checkout, path: 'reef.txt', text: '', tracked: false })
        : envelope({
            checkout,
            path: 'reef.txt',
            text: 'Reef',
            revision: 'a'.repeat(64),
            unchanged: args.includes('--known'),
            lines: 1,
          }),
  });
  await renderWithMesa(<Screen />, mesa);
  await show('git');
  const inGit = () =>
    document.querySelector<HTMLElement>('[aria-label="Session Git"] button[title="reef.txt"]') ??
    undefined;
  const compared = () => document.querySelector('[data-testid="compare-editor"]');
  await click(inGit());
  await vi.waitFor(() => expect(compared()).not.toBeNull());
  // Elsewhere a click leaves the file as it was.
  await act(async () => void side.files.open({ path: 'reef.txt' }));
  expect(compared()).not.toBeNull();
  await act(async () => side.files.setView('file::reef.txt', 'edit'));
  await (await shownEditor()).type('Reef at dawn');
  await click(inGit());
  await vi.waitFor(() => expect(compared()).not.toBeNull());
  expect(side.file?.dirty).toBe(true);
  expect(side.files.buffer('file::reef.txt')?.model.getValue()).toBe('Reef at dawn');
});

test('a session on a branch has Checks, marked while one fails, and its pull request in Git', async () => {
  const { bridge: mesa } = fakeBridge({
    'prs checks': () =>
      envelope({ pr: { number: 47, state: 'open' }, state: 'failing', checks: [], comments: [] }),
    'git status': () => envelope({ branch: 'feat/reef', changes: [], operation: null }),
    'git branches': () => envelope({ branches: [], remotes: [], default: 'origin/main' }),
  });
  await renderWithMesa(
    <Screen row={{ cwd: '/tmp/reef', gitBranch: 'feat/reef' } as never} />,
    mesa,
  );
  await show('files');
  expect(switched()).toContain('Checks, a check fails');
  // Git has its number, not another Create PR.
  await click(labelled('Git'));
  expect(document.querySelector('[aria-label="Session Git"]')?.textContent).toContain('#47');
});

test('a detached checkout drops Checks for a recorded branch', async () => {
  let branch: string | null = 'feat/reef';
  const { bridge: mesa } = fakeBridge({
    'git status': () => envelope({ branch, changes: [], operation: null }),
    'prs checks': () => envelope({ pr: null, state: null, checks: [], comments: [] }),
  });
  await renderWithMesa(<Screen row={{ cwd: '/tmp/reef', gitBranch: branch }} />, mesa);
  await show('files');
  expect(switched()).toContain('Checks');
  branch = null;
  await show('checks');
  expect(labelled('Pull request checks')?.textContent).toContain('Switch to a branch');
  await show('files');
  expect(switched()).not.toContain('Checks');
});

test('Checks follows the branch the checkout is on now, in the project folder too', async () => {
  const { bridge: mesa, calls } = fakeBridge({
    'git status': () => envelope({ branch: 'feat/kelp', changes: [], operation: null }),
    'prs checks': () => envelope({ pr: null, state: null, checks: [], comments: [] }),
  });
  await renderWithMesa(<Screen />, mesa);
  await show('files');
  expect(switched()).toContain('Checks');
  const asked = calls.filter((args) => args[1] === 'prs' && args[2] === 'checks');
  expect(asked.length).toBeGreaterThan(0);
  expect(asked.every((args) => args.includes('--branch=feat/kelp'))).toBe(true);
});

test('the Git icon counts the changed files, and says when commits are only ahead', async () => {
  let changes = [{ path: 'reef.ts' }, { path: 'kelp.ts' }];
  const { bridge: mesa } = fakeBridge({
    'git status': () => envelope({ branch: 'feat/kelp', changes, operation: null }),
    'git branches': () => envelope({ branches: [], default: 'origin/main', ahead: 2 }),
  });
  await renderWithMesa(<Screen />, mesa);
  await show('files');
  expect(switched()).toContain('Git, 2 changed files');
  expect(labelled('Git, 2 changed files')?.textContent).toBe('2');
  changes = [];
  await show('search');
  expect(switched()).toContain('Git, 2 commits ahead');
});

test('a session with a worker, or with tasks of its own, has a Crew', async () => {
  await renderWithMesa(<Screen row={{ children: ['cccccccc'] } as never} />, bridge().bridge);
  await show('diff');
  expect(switched()).toContain('Crew');
  const tasks = fakeBridge({
    diff: () => sessionDiff(),
    tasks: () => envelope({ tasks: [{ id: 't-1', title: 'Chart the reef' }] }),
  });
  await renderWithMesa(<Screen />, tasks.bridge);
  await show('diff');
  expect(switched()).toContain('Crew');
});

test("the session bar's button opens the pane on the panel last shown, and closes it", async () => {
  await renderWithMesa(<Screen row={{ children: ['cccccccc'] } as never} />, bridge().bridge);
  await click(labelled('Toggle'));
  expect(switched()).toContain('Files*');
  await click(labelled('Crew'));
  await click(labelled('Toggle'));
  expect(pane().checkVisibility()).toBe(false);
  await click(labelled('Toggle'));
  expect(switched()).toContain('Crew*');
  // A diff is read beside the column, which stays, and stays closed when it was.
  await command('D');
  expect(switched().filter((name) => name.endsWith('*'))).toEqual(['Crew*']);
  expect(tabShown()).toBe('All changes');
  await click(labelled('Toggle'));
  expect(side.open).toBeUndefined();
  expect(tabShown()).toBe('All changes');
});

test('with no terminal beside it, the pane fills the session area', async () => {
  await renderWithMesa(<Screen fill />, bridge().bridge);
  await show('diff');
  expect(pane().className).toContain('flex-1');
  expect(pane().style.width).toBe('');
  expect(labelled('Resize side pane')).toBeUndefined();
});

test('dragging the edge widens the pane as far as the session keeps 376px, one width per project', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('diff');
  const handle = () => labelled('Resize file area') as HTMLElement;
  const width = () => document.querySelector<HTMLElement>('[data-part="area"]')?.style.width;
  expect(width()).toBe('640px');
  layoutWidth(pane().parentElement, 1100);
  await pointer(handle(), 'pointerdown', { clientX: 700 });
  await pointer(document, 'pointermove', { clientX: 600 });
  expect(handle().getAttribute('aria-valuenow')).toBe('724');
  await pointer(document, 'pointermove', { clientX: 100 });
  expect(handle().getAttribute('aria-valuenow')).toBe('724');
  await pointer(document, 'pointerup', { clientX: 100 });
  await click(labelled('Browser'));
  expect(width()).toBe('724px');
  await act(async () => select('bbbbbbbb'));
  await show('browser');
  expect(width()).toBe('724px');
});

test('a panel beside the file area starts at its slimmest, and keeps a width of its own', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  const column = () => document.querySelector<HTMLElement>('[data-part="column"]')?.style.width;
  await show('logs');
  expect(column()).toBe('560px');
  await show('diff');
  expect(column()).toBe('360px');
});

test('the keys open a panel, cross to the session and back, and Escape returns to the session', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  const composer = labelled('Composer') as HTMLElement;
  composer.focus();
  // With no pane open there is nothing to cross to.
  await command('j', false);
  expect(side.open).toBeUndefined();
  await command('D');
  expect(side.tool).toBe('diff');
  expect(document.activeElement).toBe(changes());
  await command('j', false);
  expect(document.activeElement).toBe(composer);
  // A terminal's own Ctrl+J, a new line, is let through.
  const newline = new KeyboardEvent('keydown', { key: 'j', ctrlKey: true, cancelable: true });
  window.dispatchEvent(newline);
  expect(newline.defaultPrevented).toBe(false);
  expect(document.activeElement).toBe(composer);
  await command('j', false);
  expect(document.activeElement).toBe(changes());
  await press(changes(), 'Escape');
  expect(document.activeElement).toBe(composer);
  await command('B');
  expect(side.tool).toBe('browser');
  // No Crew to show: its key does nothing.
  await command('C');
  expect(side.tool).toBe('browser');
  // Nor is any panel on R.
  await command('R');
  expect(side.tool).toBe('browser');
});

test('full width covers the session until Escape', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('diff');
  await command('M');
  expect(pane().dataset.full).toBe('true');
  expect(labelled('Resize side pane')).toBeUndefined();
  expect(document.querySelector('[data-testid="session"]')?.hasAttribute('inert')).toBe(true);
  await press(changes(), 'Escape');
  expect(pane().dataset.full).toBeUndefined();
  expect(side.tool).toBe('diff');
  expect(document.activeElement).toBe(labelled('Composer'));
});

test('right-click and the pane menu share the saved orientation without closing the panel', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('files');
  const orientation = () => labelled('Shown in the column')?.getAttribute('aria-orientation');
  const option = (name: string) =>
    [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
      (item) => item.textContent === name,
    );
  expect(orientation()).toBe('horizontal');
  await act(async () => {
    labelled('Files')?.dispatchEvent(
      new MouseEvent('contextmenu', {
        bubbles: true,
        cancelable: true,
        clientX: 420,
        clientY: 120,
      }),
    );
  });
  expect(option('Horizontal')?.getAttribute('aria-checked')).toBe('true');
  expect(document.querySelector('[role="menu"]')?.textContent).toContain('Full width');
  await click(option('Vertical'));
  expect(orientation()).toBe('vertical');
  expect(side.open).toBe('files');
  labelled('Files')?.focus();
  await press(document.activeElement, 'ArrowDown');
  expect(side.open).toBe('search');
  await act(async () => toChat(true));
  expect(orientation()).toBe('vertical');
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('files');
  expect(orientation()).toBe('vertical');
  await press(labelled('Side pane menu'), 'Enter');
  expect(option('Vertical')?.getAttribute('aria-checked')).toBe('true');
  await click(option('Horizontal'));
  expect(orientation()).toBe('horizontal');
});

test('the menu lists the panels with their keys and moves the pane to the other side, remembered', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('files');
  const items = () => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
  await press(labelled('Side pane menu'), 'Enter');
  // Each item's words and its key, the modifiers' symbols left out.
  expect(items().map((item) => item.textContent?.replace(/[^ -~]/g, ''))).toEqual([
    'FilesE',
    'SearchF',
    'GitG',
    'All changesD',
    'BrowserB',
    'Back to the sessionJ',
    'Move to the left',
    'Full widthM',
  ]);
  await click(items().find((item) => item.textContent === 'Move to the left'));
  expect(pane().className).toContain('flex-row-reverse');
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('diff');
  expect(pane().className).toContain('flex-row-reverse');
});

test('a file opens beside the session, stays there while another is selected, and Mod+P opens Quick Open', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const { bridge: mesa } = fakeBridge({
    'files list': fileListing(() => [{ path: 'reef.txt', kind: 'file' }]),
    'files find': filesFound('reef.txt'),
    'files read': () =>
      envelope({ checkout, path: 'reef.txt', text: '# Reef', revision: 'a'.repeat(64), lines: 1 }),
  });
  await renderWithMesa(<Screen />, mesa);
  await show('files');
  await command('p', false);
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Go to file');
  expect(document.querySelector('[data-testid="quick-open-file"]')?.textContent).toBe('reef.txt');
  await press(document.activeElement, 'Escape');
  await command('f');
  expect(side.open).toBe('search');
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Search in files');
  await show('files');
  await act(async () => void side.files.open({ path: 'reef.txt' }));
  expect((await shownEditor()).text()).toBe('# Reef');
  // The column stays beside it.
  expect(side.open).toBe('files');
  await act(async () => select('bbbbbbbb'));
  expect(labelled('File area')?.checkVisibility()).toBe(false);
  await act(async () => select('aaaaaaaa'));
  expect((await shownEditor()).text()).toBe('# Reef');
});

test('the file shown beside a session before a restart is read again', async () => {
  const { key } = areaOf('aaaaaaaa', managedRow('aaaaaaaa').project ?? '');
  localStorage.setItem(
    key,
    JSON.stringify({ tabs: [{ path: 'reef.txt' }], active: 'file::reef.txt' }),
  );
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const { bridge: mesa } = fakeBridge({
    'files read': () =>
      envelope({ checkout, path: 'reef.txt', text: '# Reef', revision: 'a'.repeat(64), lines: 1 }),
  });
  await renderWithMesa(<Screen />, mesa);
  expect((await shownEditor()).text()).toBe('# Reef');
});

test('in a narrow window the pane takes the whole width, and Session puts it away as it was', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('diff');
  await press(changes(), 'j');
  const opened = document.querySelector('section[aria-label="notes.txt"]');
  await resizeWindow(900);
  expect(pane().dataset.full).toBe('true');
  await click(
    [...pane().querySelectorAll<HTMLElement>('button')].find(
      (b) => b.textContent?.trim() === 'Session',
    ),
  );
  expect(pane().checkVisibility()).toBe(false);
  expect(document.activeElement).toBe(labelled('Composer'));
  await command('j', false);
  expect(pane().checkVisibility()).toBe(true);
  expect(document.querySelector('section[aria-label="notes.txt"]')).toBe(opened);
});
