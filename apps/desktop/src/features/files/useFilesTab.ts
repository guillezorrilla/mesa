import { DEFAULT_APPEARANCE, FIXED_SHORTCUTS } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useCommand } from '@/lib/calls/useCommand';
import { useShortcutKeys } from '@/lib/keyboard/useShortcutKeys';
import { selectedText } from './editor/monaco/loadMonaco';
import type { FileAsked } from './search/useFileSearch';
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
  target?: FileTarget;
  /** Shows Quick Open. */
  onGoTo?: () => void;
};

/** What the Files tab shows: its side pane and what Search was asked, and the open file. */
export function useFilesTab(props: FilesTabProps) {
  const { project, root, checkout, tabs, target } = props;
  const [pane, setPane] = useState<'files' | 'search'>('files');
  const [asked, setAsked] = useState<FileAsked>();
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
  /** Shows Search with the keyboard in it, on what is asked. */
  const search = (next: FileAsked) => {
    setAsked(next);
    setPane('search');
  };
  useShortcutKeys([[FIXED_SHORTCUTS.findInFiles, () => search({ query: selectedText() })]]);
  return {
    pane,
    setPane,
    goToInput,
    asked,
    search,
    /** The file shown, when it is one of the checkout the tree is on. */
    file: isFile(shown) && shown.checkout === here ? shown : undefined,
    written: state.written,
    treeFontSize: appearance.fileTreeFontSize,
    open: (file: FileTarget, way: OpenWay = {}) =>
      void openFile(project, { ...file, checkout: here }, way, tabs.open),
    moved: (from: string, to: string | null) => tabs.moved(here, from, to),
  };
}
