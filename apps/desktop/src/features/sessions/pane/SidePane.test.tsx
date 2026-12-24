// @vitest-environment happy-dom
import type { ManagedRow } from '@mesa/core';
import { act, useState } from 'react';
import { afterEach, beforeEach, expect, test } from 'vitest';
import type { BrowserHost } from '@/lib/bridge/platform';
import {
  click,
  envelope,
  fakeBridge,
  fakePlatform,
  fill,
  layoutWidth,
  managedRow,
  pointer,
  press,
  renderWithMesa,
  sessionDiff,
} from '@/lib/testing';
import { SidePane } from './SidePane';
import { useSidePane } from './useSidePane';
import { useSidePanel } from './useSidePanel';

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
function Screen(props: { fill?: boolean; row?: Partial<ManagedRow>; chat?: boolean }) {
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
  side = useSidePanel(selected);
  const view = useSidePane({
    row: rows.find((row) => row.id === selected),
    side,
    chat,
  });
  return (
    <section>
      <div ref={view.session} inert={view.covers} data-testid="session">
        <textarea data-session-input aria-label="Composer" />
        <button type="button" aria-label="Toggle" onClick={view.button?.toggle} />
      </div>
      <SidePane
        view={view}
        rows={rows}
        panes={side.panes}
        selectedSession={selected}
        crew={NO_CREW}
        fill={props.fill}
      />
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
const labelled = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
const pane = () => labelled('Side pane') as HTMLElement;
const changes = () => labelled('Session changes') as HTMLElement;
const show = (panel: Parameters<typeof side.show>[0]) => act(async () => side.show(panel));
const switched = () =>
  [...document.querySelectorAll<HTMLElement>('[aria-label="Side panels"] button')].map(
    (button) => `${button.getAttribute('aria-label')}${button.textContent ? '*' : ''}`,
  );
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
  // A chat has it above its messages: the panel is put away until the terminal is back.
  const shown = () => [...document.querySelectorAll('aside')].at(-1)?.style.display !== 'none';
  expect(shown()).toBe(true);
  await act(async () => toChat(true));
  expect(shown()).toBe(false);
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
  await click(labelled('Diff'));
  expect(log.slice(mark)).toEqual(['hide aaaaaaaa']);
  mark = log.length;
  await click(labelled('Browser'));
  expect(log.slice(mark)).toEqual(['show aaaaaaaa']);

  mark = log.length;
  await click(labelled('Close side pane'));
  expect(labelled('Session browser')).toBeUndefined();
  expect(log.slice(mark)).toEqual(['hide aaaaaaaa', 'close aaaaaaaa']);

  // Closed while another panel shows, its view goes too.
  await show('browser');
  await show('diff');
  mark = log.length;
  await click(labelled('Close side pane'));
  expect(log.slice(mark)).toEqual(['close aaaaaaaa']);
});

test('the switch lists what the session can show, the open one by name, and keeps each panel as it was', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('diff');
  // No worker and no Logs stream here, so neither is listed.
  expect(switched()).toEqual(['Diff*', 'Browser']);
  await press(changes(), 'j');
  const opened = document.querySelector('section[aria-label="notes.txt"]');
  await click(labelled('Browser'));
  expect(switched()).toEqual(['Diff', 'Browser*']);
  await fill(labelled('Browser address') as HTMLInputElement, 'https://reef.test');
  await click(labelled('Diff'));
  expect(document.querySelector('section[aria-label="notes.txt"]')).toBe(opened);
  await click(labelled('Browser'));
  expect((labelled('Browser address') as HTMLInputElement).value).toBe('https://reef.test');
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
  await renderWithMesa(<Screen />, bridge().bridge);
  await click(labelled('Toggle'));
  expect(switched()).toContain('Diff*');
  await click(labelled('Browser'));
  await click(labelled('Toggle'));
  expect(pane().checkVisibility()).toBe(false);
  await click(labelled('Toggle'));
  expect(switched()).toContain('Browser*');
});

test('with no terminal beside it, the pane fills the session area', async () => {
  await renderWithMesa(<Screen fill />, bridge().bridge);
  await show('diff');
  expect(pane().className).toContain('flex-1');
  expect(pane().style.width).toBe('');
  expect(labelled('Resize side pane')).toBeUndefined();
});

test('dragging the edge widens the pane as far as the session keeps 256px, one width per project', async () => {
  // The width the Diff kept before the panels shared one.
  localStorage.setItem('mesa.diff.width', '720');
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('diff');
  const handle = () => labelled('Resize side pane') as HTMLElement;
  expect(pane().style.width).toBe('720px');
  layoutWidth(pane().parentElement, 1100);
  await pointer(handle(), 'pointerdown', { clientX: 700 });
  await pointer(document, 'pointermove', { clientX: 600 });
  expect(handle().getAttribute('aria-valuenow')).toBe('820');
  await pointer(document, 'pointermove', { clientX: 100 });
  expect(handle().getAttribute('aria-valuenow')).toBe('844');
  await pointer(document, 'pointerup', { clientX: 100 });
  await click(labelled('Browser'));
  expect(pane().style.width).toBe('844px');
  await act(async () => select('bbbbbbbb'));
  await show('browser');
  expect(pane().style.width).toBe('844px');
});

test('the keys open a panel, cross to the session and back, and Escape returns to the session', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  const composer = labelled('Composer') as HTMLElement;
  composer.focus();
  // With no pane open there is nothing to cross to.
  await command('j', false);
  expect(side.open).toBeUndefined();
  await command('D');
  expect(side.open).toBe('diff');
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
  expect(side.open).toBe('browser');
  // No Crew to show: its key does nothing.
  await command('C');
  expect(side.open).toBe('browser');
  // Nor is any panel on R.
  await command('R');
  expect(side.open).toBe('browser');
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
  expect(side.open).toBe('diff');
  expect(document.activeElement).toBe(labelled('Composer'));
});

test('the menu lists the panels with their keys and moves the pane to the other side, remembered', async () => {
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('diff');
  const items = () => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
  await press(labelled('Side pane menu'), 'Enter');
  // Each item's words and its key, the modifiers' symbols left out.
  expect(items().map((item) => item.textContent?.replace(/[^ -~]/g, ''))).toEqual([
    'DiffD',
    'BrowserB',
    'Back to the sessionJ',
    'Move to the left',
    'Full widthM',
  ]);
  await click(items().find((item) => item.textContent === 'Move to the left'));
  expect(pane().className).toContain('border-r');
  await renderWithMesa(<Screen />, bridge().bridge);
  await show('diff');
  expect(pane().className).toContain('border-r');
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
