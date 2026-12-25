// @vitest-environment happy-dom
import { act, useState } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import {
  button,
  click,
  deferred,
  editorConfig,
  envelope,
  failure,
  fakeBridge,
  fileListing,
  fill,
  focusBack,
  menuItems,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';

import { useFilesPane } from './browse/useFilesPane';
import { FilesTab } from './FilesTab';
import type { FileTarget } from './tabs/tab';
import { FileTabsRoot, useFileTabs } from './tabs/useFileTabs';

function Page(props: { target?: FileTarget }) {
  const tabs = useFileTabs({ key: 'files-test', project: 'lantern-cove' });
  const [checkout, setCheckout] = useState('');
  return (
    <FilesTab
      project="lantern-cove"
      root="/tmp/lantern-cove"
      checkout={checkout}
      onCheckout={setCheckout}
      tabs={tabs}
      side={useFilesPane((then) => then())}
      {...props}
    />
  );
}
const Files = (props: { target?: FileTarget }) => (
  <FileTabsRoot>
    <Page {...props} />
  </FileTabsRoot>
);

const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
const inMesa = (args: string[]) =>
  envelope({ checkout, path: args.at(-1), in: 'mesa', opened: false });
const files = (...paths: string[]) =>
  fileListing(() => paths.map((path) => ({ path, kind: 'file' })));
const REVISION = 'a'.repeat(64);
const NEXT = 'b'.repeat(64);
const holding = (text: string) => (args: string[]) =>
  envelope({ checkout, path: args.at(-1), text, revision: REVISION, lines: 1 });

const row = (path: string) =>
  [...document.querySelectorAll<HTMLElement>('[data-file-row]')].find(
    (each) => each.textContent === path,
  );
const tabs = () =>
  [...document.querySelectorAll('[aria-label="Open files"] [role=tab]')].map((tab) =>
    tab.getAttribute('aria-label'),
  );
const active = () =>
  document
    .querySelector('[aria-label="Open files"] [role=tab][aria-selected=true]')
    ?.getAttribute('aria-label');

beforeEach(() => localStorage.clear());

test('a late file read cannot replace the newer selection', async () => {
  const pending = new Map<string, (answer: unknown) => void>();
  const { bridge } = fakeBridge({
    'files list': files('a.txt', 'b.txt'),
    'files open': inMesa,
    'files read': (args) => new Promise((resolve) => pending.set(args.at(-1) ?? '', resolve)),
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.txt'));
  await click(row('b.txt'));
  await act(async () => pending.get('b.txt')?.(holding('text b')(['b.txt'])));
  expect((await shownEditor()).text()).toBe('text b');
  await act(async () => pending.get('a.txt')?.(holding('text a')(['a.txt'])));
  expect((await shownEditor()).text()).toBe('text b');
  expect(tabs()).toEqual(['a.txt', 'b.txt']);
});

test('a terminal file target selects its checkout and exact line', async () => {
  const { bridge, calls } = fakeBridge({
    'files list': files(),
    'files read': holding('one\ntwo\n'),
  });
  await renderWithMesa(
    <Files target={{ checkout: '/tmp/feature', path: 'docs/guide.txt', line: 2 }} />,
    bridge,
  );
  expect((await shownEditor()).line()).toBe(2);
  expect(calls).toContainEqual([
    '--json',
    'files',
    'read',
    '--checkout',
    '/tmp/feature',
    '--',
    'lantern-cove',
    'docs/guide.txt',
  ]);
});

test('each tab keeps its text and its undo while another shows', async () => {
  const { bridge } = fakeBridge({
    config: editorConfig({ autosave: false }),
    'files list': files('a.txt', 'b.txt'),
    'files open': inMesa,
    'files read': holding('saved'),
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.txt'));
  await (await shownEditor()).type('edited a');
  expect(active()).toBe('a.txt, not saved');
  await click(row('b.txt'));
  expect((await shownEditor()).text()).toBe('saved');
  await click(row('a.txt'));
  const back = await shownEditor();
  expect(back.text()).toBe('edited a');
  await act(async () => back.editor.trigger('test', 'undo', null));
  expect(back.text()).toBe('saved');
  expect(active()).toBe('a.txt');
});

test('closing a tab with unsaved edits asks first', async () => {
  const { bridge, calls } = fakeBridge({
    config: editorConfig({ autosave: false }),
    'files list': files('a.txt'),
    'files open': inMesa,
    'files read': holding('saved'),
  });
  const byTestId = await renderWithMesa(<Files />, bridge);
  await click(row('a.txt'));
  await (await shownEditor()).type('edited');
  await click(document.querySelector<HTMLElement>('[aria-label="Close a.txt"]') ?? undefined);
  expect(tabs()).toHaveLength(1);
  await click(byTestId('confirm-file-navigation')[0]);
  expect(tabs()).toHaveLength(0);
  expect(calls.some((args) => args[2] === 'write')).toBe(false);
});

test('a save sends the text on stdin with the revision it was read at', async () => {
  const written = deferred();
  const inputs: (string | undefined)[] = [];
  const { bridge, calls } = fakeBridge({
    'files list': files('a.txt', 'b.txt'),
    'files open': inMesa,
    'files read': holding('one\r\ntwo\n'),
    'files write': (_, stdin) => {
      inputs.push(stdin);
      return written.promise;
    },
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.txt'));
  const { editor } = await shownEditor();
  await act(
    async () =>
      void editor.executeEdits('test', [
        {
          range: { startLineNumber: 1, startColumn: 1, endLineNumber: 1, endColumn: 4 },
          text: 'uno',
        },
      ]),
  );
  await act(async () => editor.focus());
  await press(document.activeElement, 's', { metaKey: true });
  await click(row('b.txt'));
  await act(async () =>
    written.resolve(envelope({ path: 'a.txt', revision: NEXT, receipt: null })),
  );
  expect(active()).toBe('b.txt');
  expect(tabs()).toEqual(['a.txt', 'b.txt']);
  expect(calls).toContainEqual([
    '--json',
    'files',
    'write',
    '--revision',
    REVISION,
    '--',
    'lantern-cove',
    'a.txt',
  ]);
  expect(inputs).toContain('uno\r\ntwo\n');
});

test('a file changed on disk under unsaved edits asks, and Keep mine saves over it', async () => {
  let agentWrote = false;
  const { bridge, calls } = fakeBridge({
    'files list': files('a.txt'),
    'files open': inMesa,
    'files read': (args) =>
      args.includes('--known') && agentWrote
        ? envelope({ checkout, path: 'a.txt', text: 'by the agent', revision: NEXT, lines: 1 })
        : holding('saved')(args),
    'files write': (args) =>
      args.includes(REVISION)
        ? failure('the file changed on disk', 'locked')
        : envelope({ path: 'a.txt', revision: 'c'.repeat(64), receipt: null }),
  });
  const byTestId = await renderWithMesa(<Files />, bridge);
  await click(row('a.txt'));
  const { type, editor, text } = await shownEditor();
  await type('mine');
  agentWrote = true;
  await act(async () => editor.focus());
  await press(document.activeElement, 's', { metaKey: true });
  expect(byTestId('file-conflict')).toHaveLength(1);
  expect(text()).toBe('mine');
  await click(button('Keep mine'));
  expect(byTestId('file-conflict')).toHaveLength(0);
  expect(active()).toBe('a.txt');
  expect(calls.filter((args) => args[2] === 'write').at(-1)).toContain(NEXT);
});

test('a file the agent gave other line endings keeps those when it is edited next', async () => {
  let agentWrote = false;
  const inputs: (string | undefined)[] = [];
  const { bridge } = fakeBridge({
    'files list': files('a.txt', 'b.txt'),
    'files open': inMesa,
    'files read': (args) =>
      agentWrote
        ? envelope({
            checkout,
            path: args.at(-1),
            text: 'one\r\ntwo\r\n',
            revision: NEXT,
            lines: 3,
          })
        : holding('one\ntwo\n')(args),
    'files write': (_, stdin) => {
      inputs.push(stdin);
      return envelope({ path: 'a.txt', revision: 'c'.repeat(64), receipt: null });
    },
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.txt'));
  await shownEditor();
  await click(row('b.txt'));
  agentWrote = true;
  await click(row('a.txt'));
  const { editor } = await shownEditor();
  const range = { startLineNumber: 1, startColumn: 1, endLineNumber: 1, endColumn: 4 };
  await act(async () => void editor.executeEdits('test', [{ range, text: 'uno' }]));
  await act(async () => editor.focus());
  await press(document.activeElement, 's', { metaKey: true });
  expect(inputs).toEqual(['uno\r\ntwo\r\n']);
});

test('closing a file that is gone from disk asks before its edits go', async () => {
  let gone = false;
  const { bridge } = fakeBridge({
    config: editorConfig({ autosave: false }),
    'files list': files('a.txt', 'b.txt'),
    'files open': inMesa,
    'files read': (args) => (gone ? failure('no such file', 'not_found') : holding('saved')(args)),
  });
  const byTestId = await renderWithMesa(<Files />, bridge);
  await click(row('b.txt'));
  await shownEditor();
  await click(row('a.txt'));
  await (await shownEditor()).type('edited');
  gone = true;
  await click(row('a.txt'));
  expect(byTestId('file-conflict')).toHaveLength(1);
  await click(
    [...(byTestId('file-conflict')[0]?.querySelectorAll('button') ?? [])].find(
      (each) => each.textContent === 'Close',
    ),
  );
  expect(byTestId('confirm-file-navigation')).toHaveLength(1);
  expect(tabs()).toHaveLength(2);
});

test('the open files come back after a restart, without their text kept', async () => {
  const { bridge } = fakeBridge({
    'files list': files('a.txt', 'b.txt'),
    'files open': inMesa,
    'files read': holding('private words'),
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.txt'));
  await click(row('b.txt'));
  await renderWithMesa(<Files />, bridge);
  expect(tabs()).toEqual(['a.txt', 'b.txt']);
  expect((await shownEditor()).text()).toBe('private words');
  expect(JSON.stringify({ ...localStorage })).not.toContain('private');
});

test('Vim keys move without editing', async () => {
  const { bridge } = fakeBridge({
    config: editorConfig({ vim: true }),
    'files list': files('a.txt'),
    'files open': inMesa,
    'files read': holding('one\ntwo\n'),
  });
  const byTestId = await renderWithMesa(<Files />, bridge);
  await click(row('a.txt'));
  const { text } = await shownEditor();
  await act(async () => void (await import('monaco-vim')));
  expect(byTestId('vim-status')[0]?.textContent).toContain('NORMAL');
  expect(text()).toBe('one\ntwo\n');
});

test('a manual worktree without a session is selectable for Files', async () => {
  const { bridge } = fakeBridge({
    'worktrees list': () =>
      envelope([
        { path: '/tmp/repo', main: true, state: 'ready', holders: [] },
        { path: '/tmp/manual', main: false, state: 'ready', holders: [] },
      ]),
    'files list': fileListing(() => [], '/tmp/repo'),
  });
  await renderWithMesa(<Files />, bridge);
  const options = document.querySelector<HTMLSelectElement>(
    'select[aria-label="Files checkout"]',
  )?.options;
  expect([...(options ?? [])].map((option) => option.value)).toContain('/tmp/manual');
});

test('Go to file reads path:line:column as the path at that line, as terminal links do', async () => {
  const { bridge, calls } = fakeBridge({
    'files list': files(),
    'files open': inMesa,
    'files read': () =>
      envelope({
        checkout,
        path: 'src/a.ts',
        text: 'one\n',
        revision: 'a'.repeat(64),
        lines: 2,
        targetLine: 12,
      }),
  });
  await renderWithMesa(<Files />, bridge);
  const input = document.querySelector('[aria-label="Go to file and line"]') as HTMLInputElement;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(
      input,
      'src/a.ts:12:5',
    );
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () => input.form?.requestSubmit());
  expect(calls.filter((args) => args[1] === 'files' && args[2] === 'read')).toEqual([
    ['--json', 'files', 'read', '--', 'lantern-cove', 'src/a.ts'],
  ]);
  expect(calls).toContainEqual([
    '--json',
    'files',
    'open',
    '--decide',
    '--line',
    '12',
    '--',
    'lantern-cove',
    'src/a.ts',
  ]);
});

test('Enter in an empty filter opens nothing, since the first row may be a folder', async () => {
  const { bridge, calls } = fakeBridge({
    'files list': fileListing(() => [
      { path: 'docs', kind: 'directory' },
      { path: 'docs/guide.txt', kind: 'file' },
    ]),
  });
  await renderWithMesa(<Files />, bridge);
  const input = document.querySelector('[aria-label="Go to file and line"]') as HTMLInputElement;
  await act(async () => input.form?.requestSubmit());
  expect(calls.some((args) => args[1] === 'files' && args[2] === 'read')).toBe(false);
});

test('text typed while the tree renames the open file stays, under the new name', async () => {
  const renamed = deferred();
  const { bridge } = fakeBridge({
    config: editorConfig({ autosave: false }),
    'files list': files('a.txt'),
    'files open': inMesa,
    'files read': holding('saved'),
    'files rename': () => renamed.promise,
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.txt'));
  const { editor, type, text } = await shownEditor();
  await press(row('a.txt') ?? null, 'F2');
  const field = document.querySelector<HTMLInputElement>('[aria-label="New name of a.txt"]');
  if (field) field.value = 'b.ts';
  await act(async () => field?.form?.requestSubmit());
  await type('typed meanwhile');
  await act(async () => renamed.resolve(envelope({ path: 'b.ts', receipt: null })));
  expect(tabs()).toEqual(['b.ts, not saved']);
  expect(text()).toBe('typed meanwhile');
  expect((await shownEditor()).editor).toBe(editor);
  expect(editor.getModel()?.getLanguageId()).toBe('typescript');
});

test('an open image is drawn again when it changes on disk, and only then', async () => {
  let disk = { revision: '1', bytes: btoa('one') };
  const { bridge, calls } = fakeBridge({
    'files list': files('chart.png'),
    'files open': inMesa,
    'files show': (args) => {
      const unchanged = args[args.indexOf('--known') + 1] === disk.revision;
      const checkout = { project: 'lantern-cove', path: '/src/lantern-cove', registered: true };
      const image = { checkout, path: 'chart.png', kind: 'image', type: 'image/png', size: 3 };
      return envelope({
        ...image,
        revision: disk.revision,
        ...(unchanged ? { unchanged } : { bytes: disk.bytes }),
      });
    },
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('chart.png'));
  const drawn = () => document.querySelector<HTMLImageElement>('img[alt="chart.png"]')?.src;
  await vi.waitFor(() => expect(drawn()).toMatch(/^blob:/));
  const first = drawn();
  const looks = () => calls.filter((call) => call.includes('--known')).length;
  const looked = async () => {
    const before = looks();
    await vi.waitFor(() => expect(looks()).toBeGreaterThan(before), 5000);
    await act(async () => {});
  };
  await looked();
  expect(drawn()).toBe(first);
  disk = { revision: '2', bytes: btoa('two') };
  await looked();
  await vi.waitFor(() => expect(drawn()).not.toBe(first));
  expect(drawn()).toMatch(/^blob:/);
}, 15_000);

test('an SVG opens as an image, and switches to its source and back', async () => {
  const hostile =
    '<svg xmlns="http://www.w3.org/2000/svg"><script>window.ran = 1</script><image href="https://example.com/seen.png"/></svg>';
  const { bridge } = fakeBridge({
    'files list': files('chart.svg'),
    'files open': inMesa,
    'files read': holding(hostile),
  });
  await renderWithMesa(<Files />, bridge);
  const pick = (name: string) =>
    click(
      [...document.querySelectorAll<HTMLElement>('[role=radio]')].find(
        (each) => each.textContent === name,
      ),
    );
  await click(row('chart.svg'));
  // Drawn by an img, never put in the page.
  await vi.waitFor(() =>
    expect(document.querySelector<HTMLImageElement>('img[alt="chart.svg"]')?.src).toMatch(/^blob:/),
  );
  expect(document.querySelector('svg script, svg image')).toBeNull();
  expect('ran' in window).toBe(false);
  await pick('Source');
  expect((await shownEditor()).text()).toBe(hostile);
  await pick('Image');
  expect(document.querySelector('img[alt="chart.svg"]')).not.toBeNull();
  // A line of it is a line of its text.
  await fill(document.querySelector<HTMLInputElement>('[type=search]'), 'chart.svg:1');
  await act(async () =>
    document.querySelector<HTMLInputElement>('[type=search]')?.form?.requestSubmit(),
  );
  expect((await shownEditor()).text()).toBe(hostile);
  expect(tabs()).toEqual(['chart.svg']);
});

test("a tab's menu reveals and opens the file on the Mac, with the keys of a text for a text only", async () => {
  const { bridge, calls } = fakeBridge({
    'files list': files('reef.txt', 'chart.png'),
    'files open': inMesa,
    'files read': holding('Reef'),
    'files reveal': () => envelope({}),
    'files launch': () => envelope({}),
    'files show': (args) =>
      envelope(
        args.at(-1) === 'chart.png'
          ? {
              checkout,
              path: 'chart.png',
              kind: 'image',
              type: 'image/png',
              size: 3,
              revision: '1',
              bytes: btoa('one'),
            }
          : { checkout, path: args.at(-1), kind: 'text' },
      ),
  });
  await renderWithMesa(<Files />, bridge);
  const items = async () => {
    await press(document.querySelector('[aria-label="Tab menu"]'), 'Enter');
    return menuItems().map((item) => item.textContent ?? '');
  };
  const pick = (name: string) => click(menuItems().find((item) => item.textContent === name));
  await click(row('reef.txt'));
  await shownEditor();
  expect((await items()).join()).toContain('Vim');
  await pick('Reveal in Finder');
  expect(calls.at(-1)?.join(' ')).toContain('files reveal');
  await focusBack();
  await click(row('chart.png'));
  await vi.waitFor(() => expect(document.querySelector('img[alt="chart.png"]')).not.toBeNull());
  const image = (await items()).join();
  expect(image).toContain('Rename');
  expect(image).not.toMatch(/Vim|rap lines/);
  await pick('Open in default app');
  expect(calls.at(-1)?.join(' ')).toMatch(/files launch.* chart\.png$/);
});
