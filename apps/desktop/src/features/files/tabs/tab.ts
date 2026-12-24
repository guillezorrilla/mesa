import type { WorkspaceFile } from '@mesa/core';
import { readKept, writeKept } from '@/lib/keptValue';

/** A file to open: `checkout` none is the project's own folder. */
export type FileTarget = { checkout?: string; path: string; line?: number };
/** What a file's tab shows: the text to edit, it rendered, or it against another text. */
export type FileView = 'edit' | 'preview' | 'changes' | 'compare';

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
  /** The revision last read or saved. */
  revision?: string;
  dirty: boolean;
  saving: boolean;
  /** The file changed under unsaved edits (`disk` is what it holds now), or is gone. */
  conflict?: { disk?: Pick<WorkspaceFile, 'text' | 'revision'> };
  jump?: { line: number };
};
/** A tab that is no file: a tool of the session (features/sessions/pane). */
export type ToolTab = { id: string; tool: true };
export type AnyTab = FileTab | ToolTab;
export type TabsState = {
  tabs: readonly AnyTab[];
  active?: string;
  /** Counts the files written, made, renamed or deleted here, for a list of them to follow. */
  written: number;
};

export const isFile = (tab: AnyTab | undefined): tab is FileTab => Boolean(tab && 'path' in tab);
export const idOf = ({ checkout, path }: FileTarget) => `file:${checkout ?? ''}:${path}`;
export const nameOf = (path: string) => path.split('/').at(-1) ?? path;

/** What tells `tab` from others with its file name: the nearest folder that differs. */
export function folderOf(tab: FileTab, tabs: readonly AnyTab[]) {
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

/** Keeps which files are open under `key`, by path alone. */
export const keepTabs = (key: string, { tabs, active }: TabsState) =>
  writeKept(
    key,
    tabs.length
      ? JSON.stringify({
          tabs: tabs.map((tab) =>
            isFile(tab) ? { path: tab.path, checkout: tab.checkout } : { tool: tab.id },
          ),
          active,
        })
      : undefined,
  );

/** The tabs kept under `key`, none when they do not read. */
export function restoredTabs(key: string): TabsState {
  try {
    const kept = JSON.parse(readKept(key) ?? '{}') as {
      tabs?: ({ path: string; checkout?: string } | { tool: string })[];
      active?: string;
    };
    const tabs = (kept.tabs ?? []).map(
      (tab): AnyTab =>
        'tool' in tab
          ? { id: tab.tool, tool: true }
          : { ...tab, id: idOf(tab), view: 'edit', ready: false, dirty: false, saving: false },
    );
    const active = tabs.some((tab) => tab.id === kept.active) ? kept.active : tabs[0]?.id;
    return { tabs, active, written: 0 };
  } catch {
    return { tabs: [], written: 0 };
  }
}
