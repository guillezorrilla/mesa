import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useState } from 'react';
import { useCommand } from '@/lib/calls/useCommand';
import { useFilePanes } from './browse/useFilePanes';
import type { FileAsked } from './browse/useFileSearch';
import type { FileTabs } from './tabs/fileTabs';
import { type FileTarget, isFile } from './tabs/tab';
import { useTabsState } from './tabs/useFileTabs';
import { type OpenWay, useOpenFile } from './useOpenFile';

/** The links already gone to. */
const followed = new WeakSet<FileTarget>();

export type FilesTabProps = {
  project: string;
  /** The project's own folder, which a file opened there does not name. */
  root?: string;
  tabs: FileTabs;
  target?: FileTarget;
};

/** What the Files tab shows: its checkout, its side pane and what Search was asked, and the open file. */
export function useFilesTab({ project, root, tabs, target }: FilesTabProps) {
  const [checkout, setCheckout] = useState('');
  const { pane, setPane, focusPane, goToInput, searchInput } = useFilePanes();
  // What the tree asked Search for; each time counts, so Search starts over on it.
  const [asked, setAsked] = useState<FileAsked & { times: number }>();
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const state = useTabsState(tabs);
  const shown = state.tabs.find((tab) => tab.id === state.active);
  const openFile = useOpenFile();
  const here = checkout || undefined;
  const goTo = useEffectEvent((to: FileTarget) => {
    const own = to.checkout === root ? undefined : to.checkout;
    setCheckout(own ?? '');
    void tabs.open({ ...to, checkout: own });
  });
  useEffect(() => {
    // Each link once: coming back to this tab stays on the file shown last.
    if (!target || followed.has(target)) return;
    followed.add(target);
    goTo(target);
  }, [target]);
  return {
    checkout,
    setCheckout,
    pane,
    setPane,
    focusPane,
    goToInput,
    searchInput,
    asked,
    /** Shows Search on what the tree asks for. */
    search: (next: FileAsked) => {
      setAsked((last) => ({ ...next, times: (last?.times ?? 0) + 1 }));
      focusPane('search');
    },
    /** The file shown, when it is one of the checkout the tree is on. */
    file: isFile(shown) && shown.checkout === here ? shown : undefined,
    written: state.written,
    treeFontSize: appearance.fileTreeFontSize,
    open: (file: FileTarget, way: OpenWay = {}) =>
      void openFile(project, { ...file, checkout: here }, way, tabs.open),
    moved: (from: string, to: string | null) => tabs.moved(here, from, to),
  };
}
