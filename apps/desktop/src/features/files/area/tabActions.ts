import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import type { LucideIcon } from 'lucide-react';
import {
  Copy,
  FileDiff,
  History,
  Keyboard,
  Pencil,
  RotateCw,
  SquareArrowOutUpRight,
  Trash2,
  WrapText,
  X,
} from 'lucide-react';
import type { FileAt } from '@/features/git/blame/useBlame';
import { externalName } from '../editor/externalEditor';
import type { EditorSettings } from '../editor/useEditorSettings';
import { type AnyTab, isFile } from '../tabs/tab';

export type TabAction = {
  label: string;
  icon?: LucideIcon;
  shortcut?: string;
  disabled?: boolean;
  /** Offered once a commit is known to hold this file. */
  committed?: FileAt;
  run: () => void;
};

/** What the area does to a tab, each asked for by its menu. */
export type TabDoes = {
  close: (ids: readonly string[]) => void;
  /** Its changes, or none for how it was shown first. */
  showChanges: (on: boolean) => void;
  openOutside: () => void;
  reload: () => void;
  copyPath: () => void;
  /** Shows its commits, where the app can go to them. */
  history?: { of: FileAt; show: () => void };
  rename: () => void;
  remove: () => void;
  save: <K extends 'wordWrap' | 'vim'>(key: K, on: boolean) => void;
};

/** A tab's menu, in groups: on the file, on how it shows, and on the tabs. */
export function tabActions(
  tab: AnyTab,
  tabs: readonly AnyTab[],
  settings: EditorSettings,
  does: TabDoes,
): TabAction[][] {
  const ids = tabs.map((each) => each.id);
  const closing: TabAction[] = [
    {
      label: 'Close',
      icon: X,
      shortcut: FIXED_SHORTCUTS.closeTab,
      run: () => does.close([tab.id]),
    },
    {
      label: 'Close others',
      disabled: tabs.length < 2,
      run: () => does.close(ids.filter((id) => id !== tab.id)),
    },
    { label: 'Close all', run: () => does.close(ids) },
  ];
  if (!isFile(tab)) return [closing];
  const editor = externalName(settings.external);
  const changes = tab.view === 'changes';
  const read = tab.ready || Boolean(tab.viewed);
  return [
    [
      {
        label: changes ? 'Back to the file' : 'Show changes',
        icon: FileDiff,
        disabled: !tab.ready,
        run: () => does.showChanges(!changes),
      },
      ...(editor && !tab.viewed
        ? [{ label: `Open in ${editor}`, icon: SquareArrowOutUpRight, run: does.openOutside }]
        : []),
      ...(does.history
        ? [
            {
              label: 'File history',
              icon: History,
              committed: does.history.of,
              run: does.history.show,
            },
          ]
        : []),
      { label: 'Copy path', icon: Copy, run: does.copyPath },
      { label: 'Reload from disk', icon: RotateCw, run: does.reload },
    ],
    [
      {
        label: settings.wordWrap ? 'Do not wrap lines' : 'Wrap lines',
        icon: WrapText,
        shortcut: FIXED_SHORTCUTS.wrapLines,
        run: () => does.save('wordWrap', !settings.wordWrap),
      },
      {
        label: settings.vim ? 'Turn Vim keys off' : 'Turn Vim keys on',
        icon: Keyboard,
        run: () => does.save('vim', !settings.vim),
      },
    ],
    [
      { label: 'Rename', icon: Pencil, disabled: !read || tab.dirty, run: does.rename },
      {
        label: 'Delete',
        icon: Trash2,
        disabled: !read || tab.dirty,
        run: does.remove,
      },
    ],
    closing,
  ];
}
