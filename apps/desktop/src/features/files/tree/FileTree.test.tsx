// @vitest-environment happy-dom
import type { FileEntry } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import {
  click,
  editorConfig,
  envelope,
  fakeBridge,
  fakeFileDrops,
  fakeFileWatch,
  fakePlatform,
  fileListing,
  fill,
  focusBack,
  menuItems,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { FileTree } from './FileTree';

const changed = (
  path: string,
  status: NonNullable<FileEntry['status']>,
  code: string,
): FileEntry => ({
  path,
  kind: 'file',
  status,
  change: {
    path,
    index: code.charAt(0),
    workingTree: code.charAt(1),
    ...(status === 'conflicted' && { conflicted: true as const }),
  },
});
const folder = (path: string, more: Partial<FileEntry> = {}): FileEntry => ({
  path,
  kind: 'directory',
  ...more,
});

/** The tree over `disk`, whose entries a test may change as a shell would. */
async function show(
  entries: FileEntry[],
  answers: Parameters<typeof fakeBridge>[0] = {},
  opened?: { path: string; dirty: boolean },
) {
  localStorage.clear();
  const disk = { entries };
  const watch = fakeFileWatch();
  const drops = fakeFileDrops();
  const platform = fakePlatform({ files: watch.host, fileDrops: drops.host });
  const { bridge, calls } = fakeBridge({
    'files list': fileListing(() => disk.entries),
    ...answers,
  });
  const heard = { onOpen: vi.fn(), onMoved: vi.fn(), onRestored: vi.fn(), onSearch: vi.fn() };
  await renderWithMesa(
    <FileTree
      project="lantern-cove"
      checkout=""
      revision={0}
      opened={opened}
      inputRef={{ current: null }}
      fontSize={13}
      {...heard}
    />,
    bridge,
    platform,
  );
  return { disk, watch, drops, platform, calls, ...heard };
}
const rows = () => [...document.querySelectorAll<HTMLElement>('[data-file-row]')];
const paths = () => rows().map((row) => row.dataset.fileRow);
const row = (path: string) => rows().find((each) => each.dataset.fileRow === path);
const ran = (calls: string[][], command: string) =>
  calls.filter((args) => `${args[1]} ${args[2]}` === command).map((args) => args.slice(3));
async function choose(path: string, label: string) {
  await act(async () => {
    row(path)?.dispatchEvent(
      new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2 }),
    );
  });
  const item = menuItems().find((each) => each.textContent?.startsWith(label));
  if (!item) throw new Error(`no ${label} on ${path}`);
  await click(item);
  await focusBack();
}
const answered = (args: string[]) => envelope({ path: args.at(-1), receipt: null });

test('each status has its letter and its words, and a folder says it holds a change', async () => {
  await show([
    folder('dist', { status: 'ignored' }),
    folder('src', { changed: true }),
    changed('a.ts', 'modified', ' M'),
    changed('b.ts', 'added', 'A '),
    changed('c.ts', 'untracked', '??'),
    changed('d.ts', 'deleted', ' D'),
    changed('e.ts', 'conflicted', 'UU'),
    { path: 'f.ts', kind: 'file' },
  ]);
  const mark = (path: string) => {
    const at = row(path)?.querySelector('[role="img"]');
    return [at?.textContent, at?.getAttribute('aria-label')];
  };
  expect(mark('src')).toEqual(['', 'Holds changes']);
  expect(mark('a.ts')).toEqual(['M', 'Modified']);
  expect(mark('b.ts')).toEqual(['A', 'Added, staged']);
  expect(mark('c.ts')).toEqual(['U', 'Untracked']);
  expect(mark('d.ts')).toEqual(['D', 'Deleted']);
  expect(mark('e.ts')).toEqual(['!', 'Conflicted']);
  expect(mark('f.ts')).toEqual([undefined, undefined]);
  expect(row('dist')?.title).toBe('dist (Ignored)');
});

test('a folder is read when it opens, and a change on the disk keeps it open', async () => {
  const { disk, watch, calls } = await show([
    folder('src'),
    { path: 'src/a.ts', kind: 'file' },
    { path: 'b.ts', kind: 'file' },
  ]);
  expect(paths()).toEqual(['src', 'b.ts']);
  expect(ran(calls, 'files list')).toEqual([['--', 'lantern-cove', '']]);
  await click(row('src'));
  expect(paths()).toEqual(['src', 'src/a.ts', 'b.ts']);
  expect(watch.folders()).toEqual([
    '/src/lantern-cove/.git',
    '/src/lantern-cove',
    '/src/lantern-cove/src',
  ]);
  disk.entries = [...disk.entries, changed('src/new.ts', 'untracked', '??')];
  await act(async () => watch.push());
  expect(paths()).toEqual(['src', 'src/a.ts', 'src/new.ts', 'b.ts']);
});

test('folders that hold only a folder are one row, until that is switched off', async () => {
  await show([
    folder('reports', { joined: 'reports/2026/may' }),
    folder('reports/2026', { joined: 'reports/2026/may' }),
    folder('reports/2026/may'),
    { path: 'reports/2026/may/rain.csv', kind: 'file' },
  ]);
  expect(rows().map((each) => each.textContent)).toEqual(['reports/2026/may']);
  await click(rows()[0]);
  expect(paths()).toEqual(['reports/2026/may', 'reports/2026/may/rain.csv']);
  await click(document.querySelector<HTMLElement>('[aria-label^="Join folders"]') ?? undefined);
  expect(rows().map((each) => each.textContent)).toEqual(['reports', '2026', 'may', 'rain.csv']);
});

test('the filter finds files in closed folders, and Cmd+Enter searches the contents', async () => {
  const { onOpen, onSearch } = await show([
    folder('src'),
    { path: 'src/tide.ts', kind: 'file' },
    { path: 'b.ts', kind: 'file' },
  ]);
  const field = document.querySelector<HTMLInputElement>('[aria-label="Go to file and line"]');
  await press(row('b.ts'), 'f', { metaKey: true });
  await fill(field, 'tide');
  await vi.waitFor(() => expect(paths()).toEqual(['src/tide.ts']));
  await act(async () => field?.form?.requestSubmit());
  expect(onOpen).toHaveBeenCalledWith({ path: 'src/tide.ts' });
  await press(field, 'Enter', { metaKey: true });
  expect(onSearch).toHaveBeenCalledWith({ query: 'tide' });
});

test('F2 renames in place and the open file is told where it went', async () => {
  const { calls, onMoved } = await show([folder('src'), { path: 'b.ts', kind: 'file' }], {
    'files rename': answered,
  });
  await press(row('src'), 'F2');
  const field = document.querySelector<HTMLInputElement>('[aria-label="New name of src"]');
  expect(document.activeElement).toBe(field);
  await fill(field, 'lib');
  await act(async () => field?.form?.requestSubmit());
  expect(ran(calls, 'files rename')).toEqual([['--', 'lantern-cove', 'src', 'lib']]);
  expect(onMoved).toHaveBeenCalledWith('src', 'lib');
  await press(row('b.ts'), 'F2');
  await press(document.activeElement, 'Escape');
  expect(paths()).toEqual(['src', 'b.ts']);
  expect(ran(calls, 'files rename')).toHaveLength(1);
});

test('Delete asks first, and a file with changes not saved is neither moved nor deleted', async () => {
  const { calls } = await show(
    [
      { path: 'a.ts', kind: 'file' },
      { path: 'b.ts', kind: 'file' },
    ],
    { 'files delete': answered },
    { path: 'b.ts', dirty: true },
  );
  await press(row('b.ts'), 'Delete');
  expect(document.querySelector('[data-testid="file-delete-dialog"]')).toBeNull();
  await press(row('a.ts'), 'Delete');
  expect(ran(calls, 'files delete')).toHaveLength(0);
  await click(
    document.querySelector<HTMLElement>('[data-testid="confirm-file-delete"]') ?? undefined,
  );
  expect(ran(calls, 'files delete')).toEqual([['--', 'lantern-cove', 'a.ts']]);
});

test('the menu opens a file in Mesa or in the editor chosen, as Shift Cmd click does the other one', async () => {
  const { onOpen } = await show([folder('src'), { path: 'a.ts', kind: 'file' }], {
    config: editorConfig({ external: ['/usr/local/bin/code', '-g', '{file}:{line}'] }),
  });
  await choose('a.ts', 'Open in Mesa');
  expect(onOpen).toHaveBeenLastCalledWith({ path: 'a.ts' }, { in: 'mesa' });
  await choose('a.ts', 'Open in VS Code');
  expect(onOpen).toHaveBeenLastCalledWith({ path: 'a.ts' }, { in: 'external' });
  await act(async () => {
    row('a.ts')?.dispatchEvent(
      new MouseEvent('click', { bubbles: true, metaKey: true, shiftKey: true }),
    );
  });
  expect(onOpen).toHaveBeenLastCalledWith({ path: 'a.ts' }, { other: true });
});

test('the menu acts on the row under it', async () => {
  const { calls, platform, onOpen, onSearch } = await show(
    [folder('src'), changed('a.ts', 'modified', ' M')],
    {
      'files create': answered,
      'files reveal': answered,
      'files copy': answered,
      'git stage': answered,
      'git discard': () => envelope({ paths: ['a.ts'], receipt: null }),
    },
  );
  await choose('a.ts', 'Stage');
  expect(ran(calls, 'git stage')).toEqual([['--', 'lantern-cove', 'a.ts']]);
  await choose('a.ts', 'Copy path');
  await choose('a.ts', 'Copy relative path');
  expect(platform.pasteboard).toEqual(['/src/lantern-cove/a.ts', 'a.ts']);
  await choose('a.ts', 'Copy');
  expect(ran(calls, 'files copy')).toEqual([['--', 'lantern-cove', 'a.ts']]);
  await choose('src', 'Reveal in Finder');
  expect(ran(calls, 'files reveal')).toEqual([['--', 'lantern-cove', 'src']]);
  await choose('src', 'Find in folder');
  expect(onSearch).toHaveBeenCalledWith({ folder: 'src' });
  await choose('src', 'New file');
  await fill('new-file-path', 'new.ts');
  await click(
    document.querySelector<HTMLElement>('[data-testid="confirm-file-create"]') ?? undefined,
  );
  expect(ran(calls, 'files create')).toEqual([['--', 'lantern-cove', 'src/new.ts']]);
  expect(onOpen).toHaveBeenCalledWith({ path: 'src/new.ts' });
  await choose('a.ts', 'Discard changes');
  expect(ran(calls, 'git discard')).toHaveLength(0);
  await click(
    document.querySelector<HTMLElement>('[data-testid="confirm-git-discard"]') ?? undefined,
  );
  expect(ran(calls, 'git discard')).toEqual([['--yes', '--', 'lantern-cove', 'a.ts']]);
});

test('Rename in the menu puts the cursor in the name, and a renamed folder stays open', async () => {
  const { disk } = await show([folder('src'), { path: 'src/a.ts', kind: 'file' }], {
    'files rename': (args) => {
      disk.entries = [folder('lib'), { path: 'lib/a.ts', kind: 'file' }];
      return answered(args);
    },
  });
  await click(row('src'));
  await choose('src', 'Rename');
  const field = document.activeElement as HTMLInputElement;
  expect(field.getAttribute('aria-label')).toBe('New name of src');
  await fill(field, 'lib');
  await act(async () => field.form?.requestSubmit());
  expect(paths()).toEqual(['lib', 'lib/a.ts']);
});

test('files dropped on a row are copied into its folder', async () => {
  const { calls, drops } = await show([folder('src'), { path: 'a.ts', kind: 'file' }], {
    'files import': () => envelope({ paths: ['src/chart.png'], receipt: null }),
  });
  document.elementFromPoint = (_, y) => (y < 50 ? (row('src') ?? null) : document.body);
  await act(async () => drops.push({ paths: ['/Users/ada/chart.png'], x: 5, y: 5 }));
  await act(async () => drops.push({ paths: ['/Users/ada/other.png'], x: 5, y: 500 }));
  expect(ran(calls, 'files import')).toEqual([
    ['--folder=src', '--', 'lantern-cove', '/Users/ada/chart.png'],
  ]);
});
