// @vitest-environment happy-dom
import type { Config } from '@mesa/core';
import { DEFAULT_TERMINAL_PREFERENCES, TERMINAL_PRESETS } from '@mesa/core/browser';
import {
  type ILink,
  type ILinkProvider,
  type Terminal as Xterm,
  Terminal as XtermClass,
} from '@xterm/xterm';
import { act, useState } from 'react';
import { expect, test, vi } from 'vitest';
import {
  attached,
  click,
  envelope,
  failure,
  fakeBridge,
  fakeFileDrops,
  fakePlatform,
  fakeTerminals,
  fill,
  menuItems,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { Terminal } from './Terminal';

// Each xterm the component makes, so a test can read the options it was given.
const xterms = vi.hoisted(() => [] as Xterm[]);
vi.mock('@xterm/xterm', async (load) => {
  const xterm = await load<typeof import('@xterm/xterm')>();
  class Recorded extends xterm.Terminal {
    constructor(...args: ConstructorParameters<typeof xterm.Terminal>) {
      super(...args);
      xterms.push(this);
    }
  }
  return { ...xterm, Terminal: Recorded };
});

/** Whether the keyboard is in the terminal: xterm's input field has focus. */
const focused = () => Boolean(document.activeElement?.closest('.terminal-host'));

test('the session in view takes the keyboard once attached; another stays put', async () => {
  const terminals = fakeTerminals();
  const platform = fakePlatform({ terminal: terminals.host });
  await renderWithMesa(<Terminal sessionId="aaaaaaaa" />, fakeBridge().bridge, platform);
  await attached();
  expect(terminals.calls.some((call) => call[0] === 'ready')).toBe(true);
  expect(focused()).toBe(false);
  await renderWithMesa(<Terminal sessionId="bbbbbbbb" focus />, fakeBridge().bridge, platform);
  await attached();
  expect(focused()).toBe(true);
});

test('a terminal attaches once its font is there, so its rows are measured in it', async () => {
  const terminals = fakeTerminals();
  let arrives = () => {};
  const font = new Promise<void>((resolve) => {
    arrives = resolve;
  });
  const load = vi.fn((_font: string) => font);
  Object.defineProperty(document, 'fonts', { value: { load }, configurable: true });
  try {
    const platform = fakePlatform({ terminal: terminals.host });
    await renderWithMesa(<Terminal sessionId="aaaaaaaa" />, fakeBridge().bridge, platform);
    await act(async () => {});
    expect(load.mock.calls[0]?.[0]).toMatch(/^\d+px .*monospace/);
    expect(terminals.calls).toEqual([]);
    await act(async () => arrives());
    await attached();
    expect(terminals.calls.some((call) => call[0] === 'open')).toBe(true);
    expect(xterms.at(-1)?.options.fontFamily).toContain('monospace');
  } finally {
    Reflect.deleteProperty(document, 'fonts');
  }
});

test('a font picked while the first one loads is the one the terminal attaches in', async () => {
  const terminals = fakeTerminals();
  const waiting = new Map<string, () => void>();
  const load = (font: string) =>
    new Promise<void>((resolve) => {
      waiting.set(font.includes('Menlo') ? 'Menlo' : 'first', resolve);
    });
  Object.defineProperty(document, 'fonts', { value: { load }, configurable: true });
  try {
    const { bridge } = fakeBridge();
    const platform = fakePlatform({ terminal: terminals.host });
    let pick = () => {};
    const Picked = () => {
      const [fontFamily, setFont] = useState<string>(DEFAULT_TERMINAL_PREFERENCES.fontFamily);
      pick = () => setFont('Menlo');
      return <Terminal sessionId="aaaaaaaa" preferences={{ ...withTheme('follow'), fontFamily }} />;
    };
    await renderWithMesa(<Picked />, bridge, platform);
    await act(async () => pick());
    await act(async () => waiting.get('Menlo')?.());
    await act(async () => waiting.get('first')?.());
    expect(terminals.calls).toEqual([]);
    await act(async () => waiting.get('Menlo')?.());
    await attached();
    expect(xterms.at(-1)?.options.fontFamily).toBe('Menlo');
  } finally {
    Reflect.deleteProperty(document, 'fonts');
  }
});

test('Cmd+C with nothing selected in xterm is taken and sends nothing to the pty', async () => {
  const terminals = fakeTerminals();
  const platform = fakePlatform({ terminal: terminals.host });
  await renderWithMesa(<Terminal sessionId="aaaaaaaa" focus />, fakeBridge().bridge, platform);
  await attached();
  const key = (init: KeyboardEventInit) => {
    const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
    document.activeElement?.dispatchEvent(event);
    return event.defaultPrevented;
  };
  expect(key({ key: 'c', metaKey: true })).toBe(true);
  expect(terminals.calls.some((call) => call[0] === 'write')).toBe(false);
  // Paste stays the webview's own.
  expect(key({ key: 'v', metaKey: true })).toBe(false);
});

const withTheme = (theme: Config['terminal']['theme']): Config['terminal'] => ({
  ...DEFAULT_TERMINAL_PREFERENCES,
  app: 'Terminal',
  theme,
});

test('xterm gets all 20 colors of the palette', async () => {
  const platform = fakePlatform({ terminal: fakeTerminals().host });
  const ui = <Terminal sessionId="aaaaaaaa" preferences={withTheme('dracula')} />;
  await renderWithMesa(ui, fakeBridge().bridge, platform);
  await attached();
  expect(xterms.at(-1)?.options.theme).toEqual(TERMINAL_PRESETS.dracula.colors);
  expect(xterms.at(-1)?.options.theme?.red).toBe(TERMINAL_PRESETS.dracula.colors.red);
});

test('on follow, switching the interface theme recolors the open terminal', async () => {
  document.documentElement.dataset.theme = 'light';
  const platform = fakePlatform({ terminal: fakeTerminals().host });
  const ui = <Terminal sessionId="aaaaaaaa" preferences={withTheme('follow')} />;
  const byTestId = await renderWithMesa(ui, fakeBridge().bridge, platform);
  await attached();
  const term = xterms.at(-1);
  expect(term?.options.theme?.red).toBe(TERMINAL_PRESETS['mesa-light'].colors.red);
  // Claude Code's dark prompt rows (grey 237) read light, and its text keeps AA contrast.
  expect(term?.options.theme?.extendedAnsi?.[237 - 16]).toBe('#dddddd');
  expect(term?.options.minimumContrastRatio).toBe(4.5);
  await act(async () => {
    document.documentElement.dataset.theme = 'dark';
  });
  expect(term?.options.theme?.red).toBe(TERMINAL_PRESETS['mesa-dark'].colors.red);
  expect(term?.options.minimumContrastRatio).toBe(1);
  expect(byTestId('terminal-aaaaaaaa')[0]?.style.background).toBe(
    TERMINAL_PRESETS['mesa-dark'].colors.background,
  );
  delete document.documentElement.dataset.theme;
});

test('a file dropped on the terminal types its escaped path, as a terminal app does', async () => {
  const terminals = fakeTerminals();
  const drops = fakeFileDrops();
  const platform = fakePlatform({ terminal: terminals.host, fileDrops: drops.host });
  const byTestId = await renderWithMesa(
    <Terminal sessionId="aaaaaaaa" />,
    fakeBridge().bridge,
    platform,
  );
  await attached();
  const box = byTestId('terminal-aaaaaaaa')[0] as HTMLElement;
  // What lies at a point: this terminal at (200, 100), something else anywhere else.
  document.elementFromPoint = (x, y) => (x === 200 && y === 100 ? box : document.body);
  const writes = () => terminals.calls.filter((call) => call[0] === 'write').map((call) => call[2]);
  await act(async () => drops.push({ paths: ['/tmp/a.png'], x: 20, y: 20 }));
  expect(writes()).toEqual([]);
  await act(async () => drops.push({ paths: ['/Users/me/Screen Shot.png'], x: 200, y: 100 }));
  expect(writes()).toEqual(['/Users/me/Screen\\ Shot.png ']);
});

test('a window a phone holds keeps its size until Take back sizes it to this view', async () => {
  const terminals = fakeTerminals();
  const platform = fakePlatform({ terminal: terminals.host });
  const { bridge, calls } = fakeBridge({ resize: () => envelope({}) });
  const resized = () => calls.some((args) => args.includes('resize'));
  await renderWithMesa(<Terminal sessionId="aaaaaaaa" held />, bridge, platform);
  await attached();
  expect(terminals.calls.some((call) => call[0] === 'resize')).toBe(true);
  expect(resized()).toBe(false);
  const takeBack = [...document.querySelectorAll('button')].find(
    (button) => button.textContent === 'Take back',
  );
  await act(async () => takeBack?.click());
  await attached();
  expect(resized()).toBe(true);
  expect(document.body.textContent).not.toContain('Your phone is in control');
});

const shown = (extra: object = {}) =>
  envelope({
    session: 'aaaaaaaa',
    text: 'tide one\nreef\ntide two',
    columns: 80,
    mouse: false,
    ...extra,
  });
const link = envelope({
  project: 'lantern-cove',
  checkout: '/tmp/cove',
  path: 'src/a.ts',
  line: 12,
});
/** A terminal that shows `text`, and the links xterm would offer on its first line. */
async function terminalShowing(
  text: string,
  answers: Parameters<typeof fakeBridge>[0],
  props: Partial<Parameters<typeof Terminal>[0]> = {},
) {
  const terminals = fakeTerminals();
  let provider: ILinkProvider | undefined;
  const register = vi.spyOn(XtermClass.prototype, 'registerLinkProvider');
  register.mockImplementation((given) => {
    provider = given;
    return { dispose: () => {} };
  });
  const fake = fakeBridge(answers);
  const copied: string[] = [];
  const platform = fakePlatform({ terminal: terminals.host });
  platform.clipboard.write = async (words) => void copied.push(words);
  await renderWithMesa(<Terminal sessionId="aaaaaaaa" focus {...props} />, fake.bridge, platform);
  await attached();
  register.mockRestore();
  await act(async () => terminals.push('t1', text));
  await attached();
  const links = () =>
    new Promise<ILink[] | undefined>((done) => provider?.provideLinks(1, (found) => done(found)));
  const box = document.querySelector('.terminal-host') as HTMLElement;
  const rightClick = () =>
    act(async () => {
      box.firstElementChild?.dispatchEvent(
        new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2 }),
      );
      await Promise.resolve();
    });
  return { ...fake, terminals, links, rightClick, copied };
}
const pick = (words: string) =>
  click(menuItems().find((item) => item.textContent?.includes(words)));

test('a printed path is a link when its file is there: a click offers a menu, Cmd-click opens it', async () => {
  const opened: unknown[] = [];
  const { links, copied } = await terminalShowing(
    'see src/a.ts:12 and src/gone.ts:3',
    {
      scrollback: () => shown(),
      'files link': (args) => (args.at(-1) === 'src/a.ts:12' ? link : failure('no such file')),
    },
    { onFileLink: (...file) => opened.push(file) },
  );
  const found = await links();
  expect(found?.map(({ text }) => text)).toEqual(['src/a.ts:12']);
  await act(async () => found?.[0]?.activate({ metaKey: true, shiftKey: false } as MouseEvent, ''));
  expect(opened).toEqual([['aaaaaaaa', 'src/a.ts:12', {}]]);
  const open = () =>
    act(async () =>
      found?.[0]?.activate({ metaKey: false, clientX: 5, clientY: 5 } as MouseEvent, ''),
    );
  await open();
  expect(menuItems().map((item) => item.textContent)).toEqual([
    'Open beside',
    'Reveal in Finder',
    'Copy path',
  ]);
  await pick('Copy path');
  expect(copied).toEqual(['/tmp/cove/src/a.ts']);
  await open();
  await pick('Open beside');
  expect(opened.at(-1)).toEqual(['aaaaaaaa', 'src/a.ts:12', { in: 'mesa' }]);
});

test("a web link's menu starts with the place the setting names", async () => {
  const opened: unknown[] = [];
  const { links } = await terminalShowing(
    'https://example.com/tides',
    { scrollback: () => shown() },
    {
      preferences: { ...withTheme('dracula'), webLinks: 'default' },
      onWebLink: (...web) => opened.push(web),
    },
  );
  const found = await links();
  await act(async () => found?.[0]?.activate({ metaKey: false } as MouseEvent, ''));
  expect(menuItems().map((item) => item.textContent)).toEqual([
    'Open in your browser',
    'Open in the Browser panel',
    'Copy link',
  ]);
  await pick('Browser panel');
  expect(opened).toEqual([['aaaaaaaa', 'https://example.com/tides', 'mesa']]);
});

test('a link a program marks itself opens while the program has the mouse, and shows its address', async () => {
  const opened: unknown[] = [];
  await terminalShowing(
    '\x1b]8;;https://example.com/tides\x1b\\Tide tables\x1b]8;;\x1b\\',
    { scrollback: () => shown({ mouse: true }) },
    { onWebLink: (...web) => opened.push(web) },
  );
  const handler = xterms.at(-1)?.options.linkHandler;
  const range = { start: { x: 1, y: 1 }, end: { x: 11, y: 1 } };
  const url = 'https://example.com/tides';
  const box = document.querySelector('.terminal-host') as HTMLElement;
  handler?.hover?.({} as MouseEvent, url, range);
  expect(box.title).toBe(url);
  handler?.leave?.({} as MouseEvent, url, range);
  expect(box.title).toBe('');
  await act(async () => handler?.activate({ metaKey: true } as MouseEvent, url, range));
  await act(async () => handler?.activate({ metaKey: true, button: 2 } as MouseEvent, url, range));
  await act(async () =>
    handler?.activate({ metaKey: true, ctrlKey: true } as MouseEvent, url, range),
  );
  // A drag over its words, to copy them.
  box.dispatchEvent(new MouseEvent('mousedown', { clientX: 5, clientY: 5 }));
  const dragged = new MouseEvent('mouseup', { metaKey: true, clientX: 40, clientY: 5 });
  await act(async () => handler?.activate(dragged, url, range));
  expect(opened).toEqual([['aaaaaaaa', url]]);
  await act(async () => handler?.activate({ metaKey: false } as MouseEvent, url, range));
  await pick('Open in your browser');
  expect(opened.at(-1)).toEqual(['aaaaaaaa', url, 'default']);
});

test('a right-click copies the last output as plain text', async () => {
  const { rightClick, calls, copied } = await terminalShowing('reef', {
    scrollback: () => shown(),
  });
  await rightClick();
  await pick('Copy last output');
  expect(calls.at(-1)).toEqual(
    expect.arrayContaining(['scrollback', '--lines', '200', '--plain', 'aaaaaaaa']),
  );
  expect(copied).toEqual(['tide one\nreef\ntide two']);
});

test('a full-screen program with the mouse keeps the clicks: no links, no menu, no find', async () => {
  const { links, rightClick, terminals } = await terminalShowing(
    '\x1b[?1000h\x1b[?1006hhttps://example.com/tides',
    { scrollback: () => shown({ mouse: true }) },
  );
  expect(await links()).toEqual([]);
  await rightClick();
  expect(menuItems()).toHaveLength(0);
  expect(terminals.calls.at(-1)).toEqual(['write', 't1', '\x1b[<2;1;1M\x1b[<2;1;1m']);
  await press(document.activeElement, 'f', { metaKey: true });
  expect(document.querySelector('[data-testid="terminal-find"]')).toBeNull();
});

test('Cmd+F finds in all the terminal has shown, and Escape goes back to it', async () => {
  await terminalShowing('tide two', { scrollback: () => shown() });
  await press(document.activeElement, 'f', { metaKey: true });
  await attached();
  const field = document.querySelector<HTMLInputElement>('[aria-label="Find in the terminal"]');
  expect(document.activeElement).toBe(field);
  const position = () => document.querySelector('search [role=status]')?.textContent;
  await fill(field as HTMLInputElement, 'TIDE');
  expect(position()).toBe('2 of 2');
  await press(field, 'Enter', { shiftKey: true });
  expect(position()).toBe('1 of 2');
  await press(field, 'Enter');
  expect(position()).toBe('2 of 2');
  await click(document.querySelector<HTMLElement>('[aria-label="Match case"]') ?? undefined);
  expect(position()).toBe('No results');
  await click(
    document.querySelector<HTMLElement>('[aria-label="Regular expression"]') ?? undefined,
  );
  await fill(field as HTMLInputElement, 'ti(');
  expect(position()).toBe('Not an expression');
  await press(field, 'Escape');
  expect(document.querySelector('[data-testid="terminal-find"]')).toBeNull();
  expect(focused()).toBe(true);
});
