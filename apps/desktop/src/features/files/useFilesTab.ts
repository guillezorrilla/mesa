import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useRef } from 'react';
import { useCommand } from '@/lib/calls/useCommand';
import type { FilesPane } from './browse/useFilesPane';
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
  /** The checkout picked, empty for the project's own folder: the page's, for its Quick Open too. */
  checkout: string;
  onCheckout: (checkout: string) => void;
  tabs: FileTabs;
  side: FilesPane;
  target?: FileTarget;
  /** Shows Quick Open. */
  onGoTo?: () => void;
};

/** What the Files tab shows: the tree's settings and the open file. */
export function useFilesTab(props: FilesTabProps) {
  const { project, root, checkout, tabs, target } = props;
  const goToInput = useRef<HTMLInputElement>(null);
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const state = useTabsState(tabs);
  const shown = state.tabs.find((tab) => tab.id === state.active);
  const openFile = useOpenFile();
  const here = checkout || undefined;
  const goTo = useEffectEvent((to: FileTarget) => {
    const own = to.checkout === root ? undefined : to.checkout;
    props.onCheckout(own ?? '');
    void tabs.open({ ...to, checkout: own });
  });
  useEffect(() => {
    // Each link once: coming back to this tab stays on the file shown last.
    if (!target || followed.has(target)) return;
    followed.add(target);
    goTo(target);
  }, [target]);
  return {
    goToInput,
    /** The file shown, when it is one of the checkout the tree is on. */
    file: isFile(shown) && shown.checkout === here ? shown : undefined,
    written: state.written,
    treeFontSize: appearance.fileTreeFontSize,
    open: (file: FileTarget, way: OpenWay = {}) =>
      void openFile(project, { ...file, checkout: here }, way, tabs.open),
    moved: (from: string, to: string | null) => tabs.moved(here, from, to),
  };
}
