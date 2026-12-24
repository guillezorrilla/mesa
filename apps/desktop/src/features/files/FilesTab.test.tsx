// @vitest-environment happy-dom
import type { Config } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  appearanceConfig,
  button,
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  press,
  renderWithMesa,
  shownEditor,
} from '@/lib/testing';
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
const tree =
  (...paths: string[]) =>
  () =>
    envelope({
      checkout,
      entries: paths.map((path) => ({ path, kind: 'file', depth: 0 })),
      truncated: false,
    });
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

const editorConfig = (editor: Partial<Config['editor']>) => () => {
  const { data } = appearanceConfig({})() as { data: Config };
  return envelope({ ...data, editor: { ...data.editor, ...editor } });
};

beforeEach(() => localStorage.clear());

test('a late file read cannot replace the newer selection', async () => {
  const pending = new Map<string, (answer: unknown) => void>();
  const { bridge } = fakeBridge({
    'files tree': tree('a.md', 'b.md'),
    'files open': inMesa,
    'files read': (args) => new Promise((resolve) => pending.set(args.at(-1) ?? '', resolve)),
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.md'));
  await click(row('b.md'));
  await act(async () => pending.get('b.md')?.(holding('text b')(['b.md'])));
  expect((await shownEditor()).text()).toBe('text b');
  await act(async () => pending.get('a.md')?.(holding('text a')(['a.md'])));
  expect((await shownEditor()).text()).toBe('text b');
  expect(tabs()).toEqual(['a.md', 'b.md']);
});

test('a terminal file target selects its checkout and exact line', async () => {
  const { bridge, calls } = fakeBridge({
    'files tree': tree(),
    'files read': holding('one\ntwo\n'),
  });
  await renderWithMesa(
    <Files target={{ checkout: '/tmp/feature', path: 'docs/guide.md', line: 2 }} />,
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
    'docs/guide.md',
  ]);
});

test('each tab keeps its text and its undo while another shows', async () => {
  const { bridge } = fakeBridge({
    config: editorConfig({ autosave: false }),
    'files tree': tree('a.md', 'b.md'),
    'files open': inMesa,
    'files read': holding('saved'),
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.md'));
  await (await shownEditor()).type('edited a');
  expect(active()).toBe('a.md, not saved');
  await click(row('b.md'));
  expect((await shownEditor()).text()).toBe('saved');
  await click(row('a.md'));
  const back = await shownEditor();
  expect(back.text()).toBe('edited a');
  await act(async () => back.editor.trigger('test', 'undo', null));
  expect(back.text()).toBe('saved');
  expect(active()).toBe('a.md');
});

test('closing a tab with unsaved edits asks first', async () => {
  const { bridge, calls } = fakeBridge({
    config: editorConfig({ autosave: false }),
    'files tree': tree('a.md'),
    'files open': inMesa,
    'files read': holding('saved'),
  });
  const byTestId = await renderWithMesa(<Files />, bridge);
  await click(row('a.md'));
  await (await shownEditor()).type('edited');
  await click(document.querySelector<HTMLElement>('[aria-label="Close a.md"]') ?? undefined);
  expect(tabs()).toHaveLength(1);
  await click(byTestId('confirm-file-navigation')[0]);
  expect(tabs()).toHaveLength(0);
  expect(calls.some((args) => args[2] === 'write')).toBe(false);
});

test('a save sends the text on stdin with the revision it was read at', async () => {
  const written = deferred();
  const inputs: (string | undefined)[] = [];
  const { bridge, calls } = fakeBridge({
    'files tree': tree('a.md', 'b.md'),
    'files open': inMesa,
    'files read': holding('one\r\ntwo\n'),
    'files write': (_, stdin) => {
      inputs.push(stdin);
      return written.promise;
    },
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.md'));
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
  await click(row('b.md'));
  await act(async () => written.resolve(envelope({ path: 'a.md', revision: NEXT, receipt: null })));
  expect(active()).toBe('b.md');
  expect(tabs()).toEqual(['a.md', 'b.md']);
  expect(calls).toContainEqual([
    '--json',
    'files',
    'write',
    '--revision',
    REVISION,
    '--',
    'lantern-cove',
    'a.md',
  ]);
  expect(inputs).toContain('uno\r\ntwo\n');
});

test('a file changed on disk under unsaved edits asks, and Keep mine saves over it', async () => {
  let agentWrote = false;
  const { bridge, calls } = fakeBridge({
    'files tree': tree('a.md'),
    'files open': inMesa,
    'files read': (args) =>
      args.includes('--known') && agentWrote
        ? envelope({ checkout, path: 'a.md', text: 'by the agent', revision: NEXT, lines: 1 })
        : holding('saved')(args),
    'files write': (args) =>
      args.includes(REVISION)
        ? failure('the file changed on disk', 'locked')
        : envelope({ path: 'a.md', revision: 'c'.repeat(64), receipt: null }),
  });
  const byTestId = await renderWithMesa(<Files />, bridge);
  await click(row('a.md'));
  const { type, editor, text } = await shownEditor();
  await type('mine');
  agentWrote = true;
  await act(async () => editor.focus());
  await press(document.activeElement, 's', { metaKey: true });
  expect(byTestId('file-conflict')).toHaveLength(1);
  expect(text()).toBe('mine');
  await click(button('Keep mine'));
  expect(byTestId('file-conflict')).toHaveLength(0);
  expect(active()).toBe('a.md');
  expect(calls.filter((args) => args[2] === 'write').at(-1)).toContain(NEXT);
});

test('the open files come back after a restart, without their text kept', async () => {
  const { bridge } = fakeBridge({
    'files tree': tree('a.md', 'b.md'),
    'files open': inMesa,
    'files read': holding('private words'),
  });
  await renderWithMesa(<Files />, bridge);
  await click(row('a.md'));
  await click(row('b.md'));
  await renderWithMesa(<Files />, bridge);
  expect(tabs()).toEqual(['a.md', 'b.md']);
  expect((await shownEditor()).text()).toBe('private words');
  expect(JSON.stringify({ ...localStorage })).not.toContain('private');
});

test('Vim keys move without editing', async () => {
  const { bridge } = fakeBridge({
    config: editorConfig({ vim: true }),
    'files tree': tree('a.md'),
    'files open': inMesa,
    'files read': holding('one\ntwo\n'),
  });
  const byTestId = await renderWithMesa(<Files />, bridge);
  await click(row('a.md'));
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
    'files tree': () =>
      envelope({
        checkout: { project: 'lantern-cove', path: '/tmp/repo', registered: true },
        entries: [],
        truncated: false,
      }),
  });
  await renderWithMesa(<Files />, bridge);
  const options = document.querySelector<HTMLSelectElement>(
    'select[aria-label="Files checkout"]',
  )?.options;
  expect([...(options ?? [])].map((option) => option.value)).toContain('/tmp/manual');
});

test('Go to file reads path:line:column as the path at that line, as terminal links do', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const { bridge, calls } = fakeBridge({
    'files tree': () => envelope({ checkout, entries: [], truncated: false }),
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
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const { bridge, calls } = fakeBridge({
    'files tree': () =>
      envelope({
        checkout,
        entries: [
          { path: 'docs', kind: 'directory', depth: 0 },
          { path: 'docs/guide.md', kind: 'file', depth: 1 },
        ],
        truncated: false,
      }),
  });
  await renderWithMesa(<Files />, bridge);
  const input = document.querySelector('[aria-label="Go to file and line"]') as HTMLInputElement;
  await act(async () => input.form?.requestSubmit());
  expect(calls.some((args) => args[1] === 'files' && args[2] === 'read')).toBe(false);
});

test('the file tree and file search results use the profile tree size', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const { bridge } = fakeBridge({
    config: appearanceConfig({ fileTreeFontSize: 18 }),
    'files tree': () =>
      envelope({ checkout, entries: [{ path: 'a.md', kind: 'file', depth: 0 }], truncated: false }),
    'files search': () =>
      envelope({ hits: [{ path: 'a.md', line: 1, preview: 'alpha' }], truncated: false }),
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
  expect(sizeOf('[aria-label="File search results"] [data-file-row]')).toBe('18px');
});
