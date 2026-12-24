import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { useState } from 'react';
import { useShortcutKeys } from '@/lib/keyboard/useShortcutKeys';
import { selectedText } from '../editor/monaco/loadMonaco';
import type { FileAsked } from '../search/useFileSearch';

/**
 * The Files tab's side pane, Files or Search, and what Search was asked. The page around the tab has
 * it, so its shortcut works on every tab: `toFiles` shows the Files tab, once the one shown may be left.
 */
export function useFilesPane(toFiles: (then: () => void) => void) {
  const [pane, setPane] = useState<'files' | 'search'>('files');
  const [asked, setAsked] = useState<FileAsked>();
  /** Shows Search with the keyboard in it, on what is asked. */
  const search = (next: FileAsked) => {
    setAsked(next);
    setPane('search');
  };
  const find = () => {
    const query = selectedText();
    toFiles(() => search({ query }));
  };
  useShortcutKeys([[FIXED_SHORTCUTS.findInFiles, find]]);
  return { pane, setPane, asked, search };
}
export type FilesPane = ReturnType<typeof useFilesPane>;
