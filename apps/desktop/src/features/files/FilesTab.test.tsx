// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test } from 'vitest';
import {
  appearanceConfig,
  click,
  deferred,
  envelope,
  fakeBridge,
  fileListing,
  renderWithMesa,
  shownAsText,
} from '@/lib/testing';
import { FilesTab } from './FilesTab';

test('a late file read cannot replace the newer selection', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const pending = new Map<string, (answer: unknown) => void>();
  const { bridge } = fakeBridge({
    'files list': fileListing(() => [
      { path: 'a.md', kind: 'file' },
      { path: 'b.md', kind: 'file' },
    ]),
    'files show': shownAsText,
    'files read': (args) => new Promise((resolve) => pending.set(args.at(-1) ?? '', resolve)),
  });
  const byTestId = await renderWithMesa(
    <FilesTab project="lantern-cove" onDirtyChange={() => {}} />,
    bridge,
  );
  const rows = [...document.querySelectorAll<HTMLButtonElement>('[aria-label="File tree"] button')];
  await click(rows[0]);
  await click(rows[1]);
  const answer = (path: string) =>
    envelope({ checkout, path, text: path, revision: 'a'.repeat(64), lines: 1 });
  await act(async () => pending.get('b.md')?.(answer('b.md')));
  expect((byTestId('file-editor-text')[0] as HTMLTextAreaElement).value).toBe('b.md');
  await act(async () => pending.get('a.md')?.(answer('a.md')));
  expect((byTestId('file-editor-text')[0] as HTMLTextAreaElement).value).toBe('b.md');
});

test('a terminal file target selects its checkout and exact line', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/feature', registered: false };
  const { bridge, calls } = fakeBridge({
    'files list': fileListing(() => []),
    'files show': shownAsText,
    'files read': () =>
      envelope({
        checkout,
        path: 'docs/guide.md',
        text: 'one\ntwo\n',
        revision: 'a'.repeat(64),
        lines: 3,
        targetLine: 2,
      }),
  });
  const byTestId = await renderWithMesa(
    <FilesTab
      project="lantern-cove"
      onDirtyChange={() => {}}
      target={{ checkout: '/tmp/feature', path: 'docs/guide.md', line: 2 }}
    />,
    bridge,
  );
  expect(
    calls.some(
      (args) =>
        args[1] === 'files' &&
        args[2] === 'read' &&
        args.includes('/tmp/feature') &&
        args.includes('2'),
    ),
  ).toBe(true);
  expect((byTestId('file-editor-text')[0] as HTMLTextAreaElement).selectionStart).toBe(4);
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
  await renderWithMesa(<FilesTab project="lantern-cove" onDirtyChange={() => {}} />, bridge);
  const options = document.querySelector<HTMLSelectElement>(
    'select[aria-label="Files checkout"]',
  )?.options;
  expect([...(options ?? [])].map((option) => option.value)).toContain('/tmp/manual');
});

test('a save that lands after switching files keeps the newly opened file', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const written = deferred();
  const { bridge } = fakeBridge({
    'files list': fileListing(() => [
      { path: 'a.md', kind: 'file' },
      { path: 'b.md', kind: 'file' },
    ]),
    'files show': shownAsText,
    'files read': (args) =>
      envelope({ checkout, path: args.at(-1), text: 'saved', revision: 'a'.repeat(64), lines: 1 }),
    'files write': () => written.promise,
  });
  const byTestId = await renderWithMesa(
    <FilesTab project="lantern-cove" onDirtyChange={() => {}} />,
    bridge,
  );
  const rows = () => [
    ...document.querySelectorAll<HTMLButtonElement>('[aria-label="File tree"] button'),
  ];
  const buttons = () => [...(byTestId('files-workspace')[0]?.querySelectorAll('button') ?? [])];
  await click(rows()[0]);
  await act(async () => {
    const editor = byTestId('file-editor-text')[0] as HTMLTextAreaElement;
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(
      editor,
      'edited a',
    );
    editor.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await click(buttons().find((button) => button.textContent === 'Save'));
  await click(rows()[1]);
  await click(byTestId('confirm-file-discard')[0]);
  expect(byTestId('files-workspace')[0]?.querySelector('h3[title]')?.textContent).toBe('b.md');
  await act(async () =>
    written.resolve(envelope({ path: 'a.md', revision: 'b'.repeat(64), receipt: null })),
  );
  expect(byTestId('files-workspace')[0]?.querySelector('h3[title]')?.textContent).toBe('b.md');
  expect((byTestId('file-editor-text')[0] as HTMLTextAreaElement).value).toBe('saved');
});

test('Go to file reads path:line:column as the path at that line, as terminal links do', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const { bridge, calls } = fakeBridge({
    'files list': fileListing(() => []),
    'files show': shownAsText,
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
  await renderWithMesa(<FilesTab project="lantern-cove" onDirtyChange={() => {}} />, bridge);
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
    ['--json', 'files', 'read', '--line', '12', '--', 'lantern-cove', 'src/a.ts'],
  ]);
});

test('Enter in an empty filter opens nothing, since the first row may be a folder', async () => {
  const { bridge, calls } = fakeBridge({
    'files list': fileListing(() => [
      { path: 'docs', kind: 'directory' },
      { path: 'docs/guide.md', kind: 'file' },
    ]),
  });
  await renderWithMesa(<FilesTab project="lantern-cove" onDirtyChange={() => {}} />, bridge);
  const input = document.querySelector('[aria-label="Go to file and line"]') as HTMLInputElement;
  await act(async () => input.form?.requestSubmit());
  expect(calls.some((args) => args[1] === 'files' && args[2] === 'read')).toBe(false);
});

test('the file tree and file search results use the profile tree size, and a name opens as what it is', async () => {
  const { bridge, calls } = fakeBridge({
    config: appearanceConfig({ fileTreeFontSize: 18 }),
    'files list': fileListing(() => [{ path: 'a.md', kind: 'file' }]),
    'files search': () =>
      envelope({
        mode: 'name',
        hits: [{ path: 'a.md', line: 1, preview: 'alpha' }],
        truncated: false,
      }),
    'files show': shownAsText,
  });
  await renderWithMesa(<FilesTab project="lantern-cove" onDirtyChange={() => {}} />, bridge);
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

/** Types `text` over what the editor holds. */
const type = (editor: HTMLTextAreaElement, text: string) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(
      editor,
      text,
    );
    editor.dispatchEvent(new Event('input', { bubbles: true }));
  });

test('text typed while the tree renames the open file stays, under the new name', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const renamed = deferred();
  const { bridge } = fakeBridge({
    'files list': fileListing(() => [{ path: 'a.md', kind: 'file' }]),
    'files show': shownAsText,
    'files read': (args) =>
      envelope({ checkout, path: args.at(-1), text: 'saved', revision: 'a'.repeat(64), lines: 1 }),
    'files rename': () => renamed.promise,
  });
  const byTestId = await renderWithMesa(
    <FilesTab project="lantern-cove" onDirtyChange={() => {}} />,
    bridge,
  );
  const row = document.querySelector<HTMLElement>('[data-file-row="a.md"]');
  await click(row ?? undefined);
  await act(async () => {
    row?.dispatchEvent(new KeyboardEvent('keydown', { key: 'F2', bubbles: true }));
  });
  const field = document.querySelector<HTMLInputElement>('[aria-label="New name of a.md"]');
  if (field) field.value = 'b.md';
  await act(async () => field?.form?.requestSubmit());
  const editor = () => byTestId('file-editor-text')[0] as HTMLTextAreaElement;
  const before = editor();
  before.focus();
  await type(before, 'typed meanwhile');
  await act(async () => renamed.resolve(envelope({ path: 'b.md', receipt: null })));
  expect(byTestId('files-workspace')[0]?.querySelector('h3[title]')?.textContent).toBe('b.md *');
  expect(editor().value).toBe('typed meanwhile');
  expect(editor()).toBe(before);
  expect(document.activeElement).toBe(before);
});

test('an SVG opens as an image, and switches to its source and back', async () => {
  const checkout = { project: 'lantern-cove', path: '/tmp/lantern-cove', registered: true };
  const { bridge } = fakeBridge({
    'files list': fileListing(() => [{ path: 'chart.svg', kind: 'file' }]),
    'files show': () =>
      envelope({
        checkout,
        path: 'chart.svg',
        kind: 'image',
        type: 'image/svg+xml',
        size: 6,
        bytes: btoa('<svg/>'),
      }),
    'files read': () =>
      envelope({
        checkout,
        path: 'chart.svg',
        text: '<svg/>',
        revision: 'a'.repeat(64),
        lines: 1,
      }),
  });
  const byTestId = await renderWithMesa(
    <FilesTab project="lantern-cove" onDirtyChange={() => {}} />,
    bridge,
  );
  const press = (selector: string) =>
    click(document.querySelector<HTMLElement>(selector) ?? undefined);
  await press('[data-file-row="chart.svg"]');
  expect(document.querySelector('img[alt="chart.svg"]')).not.toBeNull();
  await press('[aria-label="Show the source"]');
  expect((byTestId('file-editor-text')[0] as HTMLTextAreaElement).value).toBe('<svg/>');
  await press('[aria-label="Show the image"]');
  expect(document.querySelector('img[alt="chart.svg"]')).not.toBeNull();
});
