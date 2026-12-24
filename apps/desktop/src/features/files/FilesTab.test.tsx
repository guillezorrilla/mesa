// @vitest-environment happy-dom
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  appearanceConfig,
  button,
  click,
  deferred,
  editorConfig,
  envelope,
  failure,
  fakeBridge,
  fileListing,
  fill,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';

import { FilesTab } from './FilesTab';
import type { FileTarget } from './tabs/tab';
import { FileTabsRoot, useFileTabs } from './tabs/useFileTabs';

function Page(props: { target?: FileTarget }) {
  const tabs = useFileTabs({ key: 'files-test', project: 'lantern-cove' });
  return <FilesTab project="lantern-cove" root="/tmp/lantern-cove" tabs={tabs} {...props} />;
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

test('the file tree and file search results use the profile tree size, and a name opens as what it is', async () => {
  const { bridge, calls } = fakeBridge({
    config: appearanceConfig({ fileTreeFontSize: 18 }),
    'files list': fileListing(() => [{ path: 'a.txt', kind: 'file' }]),
    'files search': () =>
      envelope({
        mode: 'name',
        hits: [{ path: 'a.txt', line: 1, preview: 'alpha' }],
        truncated: false,
      }),
  });
  await renderWithMesa(<Files />, bridge);
  const sizeOf = (selector: string) => {
    const row = document.querySelector<HTMLElement>(selector);
    return row && getComputedStyle(row).fontSize;
  };
  expect(sizeOf('[aria-label="File tree"] [data-file-row]')).toBe('18px');
  await click(
    [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(
      (tab) => tab.textContent === 'Search',
    ),
  );
  const field = document.querySelector<HTMLInputElement>('[aria-label="Search files"]');
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(field, 'alpha');
    field?.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await click(
    document.querySelector<HTMLButtonElement>('[aria-label="Run file search"]') ?? undefined,
  );
  const hit = '[aria-label="File search results"] [data-file-row]';
  expect(sizeOf(hit)).toBe('18px');
  await click(document.querySelector<HTMLElement>(hit) ?? undefined);
  expect(calls.some((args) => args[1] === 'files' && args[2] === 'show')).toBe(true);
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

test('an SVG opens as an image, and switches to its source and back', async () => {
  const { bridge } = fakeBridge({
    'files list': files('chart.svg'),
    'files open': inMesa,
    'files show': () =>
      envelope({
        checkout,
        path: 'chart.svg',
        kind: 'image',
        type: 'image/svg+xml',
        size: 6,
        bytes: btoa('<svg/>'),
      }),
    'files read': holding('<svg/>'),
  });
  await renderWithMesa(<Files />, bridge);
  const labelled = (label: string) =>
    document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
  await click(row('chart.svg'));
  expect(document.querySelector('img[alt="chart.svg"]')).not.toBeNull();
  await click(labelled('Show the source'));
  expect((await shownEditor()).text()).toBe('<svg/>');
  await click(labelled('Show the image'));
  expect(document.querySelector('img[alt="chart.svg"]')).not.toBeNull();
  // A line of it is a line of its text.
  await fill(document.querySelector<HTMLInputElement>('[type=search]'), 'chart.svg:1');
  await act(async () =>
    document.querySelector<HTMLInputElement>('[type=search]')?.form?.requestSubmit(),
  );
  expect((await shownEditor()).text()).toBe('<svg/>');
  expect(tabs()).toEqual(['chart.svg']);
});
