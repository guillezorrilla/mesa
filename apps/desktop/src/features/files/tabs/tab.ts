import type { ShownFile, WorkspaceFile } from '@mesa/core';
import { readKept, writeKept } from '@/lib/keptValue';
import { nameOf } from '@/lib/text/path';

/** A file to open: `checkout` none is the project's own folder. */
export type FileTarget = {
  checkout?: string;
  path: string;
  line?: number;
  /** From 1, with the `length` to select from there on. */
  column?: number;
  length?: number;
  /** Puts the keyboard in the file, with no line to go to. */
  focus?: boolean;
  /** Shows what changed in it, whatever its tab showed; `line` is then for an editor outside Mesa. */
  view?: 'changes';
};
/** Where the editor goes once: without a line it only takes the keyboard. */
export type Jump = Pick<FileTarget, 'line' | 'column' | 'length'>;
/** What a file's tab shows: its source to edit, it drawn, or it against another text. */
export type FileView = 'edit' | 'rendered' | 'changes' | 'compare';

export type FileTab = {
  id: string;
  path: string;
  checkout?: string;
  view: FileView;
  /** Why it cannot be read; undefined while it can. */
  error?: string;
  /** Read, so its buffer is there. */
  ready: boolean;
  readOnly?: boolean;
  /** An image, a PDF or another file that is not text, which has no buffer. */
  viewed?: ShownFile;
  /** One over the size limit was asked for. */
  anySize?: boolean;
  /** The revision last read or saved. */
  revision?: string;
  /** The last commit when it was last looked at. */
  head?: string | null;
  dirty: boolean;
  saving: boolean;
  /** The file changed under unsaved edits (`disk` is what it holds now), or is gone. */
  conflict?: { disk?: Pick<WorkspaceFile, 'text' | 'revision'> };
  jump?: Jump;
};
/** A tab that is no file: a tool of the session (features/sessions/pane). */
type ToolTab = { id: string; tool: true };
export type AnyTab = FileTab | ToolTab;
export type TabsState = {
  tabs: readonly AnyTab[];
  active?: string;
  /** Put away, with every tab kept. */
  hidden?: boolean;
  /** Counts the files written, made, renamed or deleted here, for a list of them to follow. */
  written: number;
};

export const isFile = (tab: AnyTab | undefined): tab is FileTab => Boolean(tab && 'path' in tab);
export const idOf = ({ checkout, path }: Pick<FileTarget, 'checkout' | 'path'>) =>
  `file:${checkout ?? ''}:${path}`;

/** The tab of a file not read yet. */
export const newTab = ({ checkout, path, view }: FileTarget): FileTab => ({
  id: idOf({ checkout, path }),
  path,
  checkout,
  view: view ?? 'edit',
  ready: false,
  dirty: false,
  saving: false,
});

/** What tells `tab` from others with its file name: the nearest folder that differs. */
export function twinFolder(tab: FileTab, tabs: readonly AnyTab[]) {
  const twins = tabs.filter(
    (each): each is FileTab =>
      isFile(each) && each.id !== tab.id && nameOf(each.path) === nameOf(tab.path),
  );
  if (!twins.length) return undefined;
  const folders = tab.path.split('/').slice(0, -1);
  for (let depth = 1; depth <= folders.length; depth++) {
    const tail = folders.slice(-depth).join('/');
    const same = (path: string) => path.split('/').slice(0, -1).slice(-depth).join('/') === tail;
    if (!twins.some((twin) => same(twin.path))) return tail;
  }
  // The same path in two checkouts, or a file at the top.
  return folders.join('/') || (tab.checkout ? nameOf(tab.checkout) : '/');
}

/** Keeps which files are open under `key`, by path alone; a tool's tab is for this run only. */
export const keepTabs = (key: string, { tabs, active, hidden }: TabsState) => {
  const files = tabs.filter(isFile);
  writeKept(
    key,
    files.length
      ? JSON.stringify({
          tabs: files.map(({ path, checkout }) => ({ path, checkout })),
          active: active && idOf(files.find((tab) => tab.id === active) ?? { path: '' }),
          hidden,
        })
      : undefined,
  );
};

/** The tabs kept under `key`, none when they do not read. */
export function restoredTabs(key: string): TabsState {
  try {
    const kept = JSON.parse(readKept(key) ?? '{}') as {
      tabs?: { path: string; checkout?: string }[];
      active?: string;
      hidden?: boolean;
    };
    const tabs = (kept.tabs ?? []).map(newTab);
    const active = tabs.some((tab) => tab.id === kept.active) ? kept.active : tabs[0]?.id;
    return { tabs, active, hidden: kept.hidden, written: 0 };
  } catch {
    return { tabs: [], written: 0 };
  }
}
