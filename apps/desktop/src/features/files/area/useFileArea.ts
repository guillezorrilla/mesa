import { type RefObject, useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { useShowGit } from '@/features/git/blame/useShowGit';
import { useCopyText } from '@/lib/calls/useCopyText';
import { useKept } from '@/lib/keptValue';
import { focusPanelBody } from '@/lib/keyboard/focusPanelBody';
import { drawnAs } from '../drawnAs';
import { useEditorSettings } from '../editor/useEditorSettings';
import type { Rendered } from '../rendered/RenderedFile';
import type { FileTabs } from '../tabs/fileTabs';
import { firstView } from '../tabs/firstView';
import { type AnyTab, type FileTab, type FileView, isFile } from '../tabs/tab';
import { useTabsState } from '../tabs/useFileTabs';
import { useOpenFile } from '../useOpenFile';
import { useViewerActions } from '../viewer/useViewerActions';
import { tabActions } from './tabActions';
import { useAreaKeys } from './useAreaKeys';

/** The views of a file that is drawn, in the order its key goes through them. */
const VIEWS: readonly FileView[] = ['rendered', 'edit', 'changes'];

/** What the area asks before it does it. */
export type AreaAsked =
  | { kind: 'close'; ids: readonly string[] }
  | { kind: 'reload' | 'rename' | 'delete'; id: string };

/** What a File area holds and does: the tab shown, each tab's menu, its keys, and what it asks first. */
export function useFileArea(props: {
  tabs: FileTabs;
  project: string;
  area: RefObject<HTMLElement | null>;
  /** Its keys work wherever the keyboard is. */
  wholeScreen?: boolean;
  /** The last tab was closed. */
  onEmptied?: () => void;
}) {
  const { tabs, project } = props;
  const state = useTabsState(tabs);
  const { settings, save, saving } = useEditorSettings();
  const [asked, setAsked] = useState<AreaAsked>();
  const copy = useCopyText();
  const openFile = useOpenFile();
  const { away, launch, reveal } = useViewerActions();
  const shown = state.tabs.find((tab) => tab.id === state.active);
  const file = isFile(shown) ? shown : undefined;
  const [outline, keepOutline] = useKept('mesa.files.outline');
  const text = useRef<Rendered>(null);
  const [line, setLine] = useState(1);
  const showGit = useShowGit(project);

  // The file shown was only listed until now after a restart, and may have changed while hidden.
  useEffect(() => {
    const { active } = tabs.state();
    if (active) tabs.show(active);
  }, [tabs]);

  /** Shows another tab and keeps the keyboard in the area, whose next key would else go nowhere. */
  const move = (change: () => void) => {
    flushSync(change);
    focusPanelBody(props.area.current?.parentElement);
  };
  const emptied = () => {
    if (!tabs.state().tabs.length) props.onEmptied?.();
  };
  const close = async (ids: readonly string[]) => {
    const unsaved = await tabs.unsaved(ids);
    if (unsaved.length) {
      setAsked({ kind: 'close', ids });
      return;
    }
    move(() => tabs.close(ids));
    emptied();
  };
  const copyPath = (path: string) => copy(path, 'the path');
  const menuOf = (tab: AnyTab) => {
    const at = isFile(tab) && { project, checkout: tab.checkout, path: tab.path };
    return tabActions(tab, state.tabs, settings, {
      close: (ids) => void close(ids),
      showChanges: (on) => {
        tabs.show(tab.id);
        const length = tabs.buffer(tab.id)?.model.getValueLength() ?? 0;
        const first =
          isFile(tab) && !tab.dirty ? firstView(tab.path, length, settings.markdown) : 'edit';
        tabs.setView(tab.id, on ? 'changes' : first);
      },
      openOutside: () => {
        if (!isFile(tab)) return;
        const { checkout, path } = tab;
        const view = tabs.buffer(tab.id)?.view.current;
        const line = view?.cursorState[0]?.position.lineNumber;
        void openFile(project, { checkout, path, line }, { in: 'external' }, () => undefined);
      },
      mac: {
        away,
        launch: () => at && void launch(at),
        reveal: () => at && void reveal(at),
      },
      reload: () =>
        isFile(tab) && tab.dirty
          ? setAsked({ kind: 'reload', id: tab.id })
          : void tabs.reload(tab.id),
      copyPath: () => isFile(tab) && void copyPath(tab.path),
      history:
        showGit && at
          ? { of: at, show: () => showGit({ checkout: at.checkout, path: at.path }) }
          : undefined,
      rename: () => setAsked({ kind: 'rename', id: tab.id }),
      remove: () => setAsked({ kind: 'delete', id: tab.id }),
      save: (key, on) => !saving && void save(key, on),
    });
  };
  useAreaKeys({
    area: props.area,
    always: props.wholeScreen,
    onSave: () => file && void tabs.save(file.id),
    onClose: () => shown && void close([shown.id]),
    onPrevious: () => {
      const previous = tabs.previous();
      if (previous) move(() => tabs.show(previous));
    },
    onWrap: () => !saving && void save('wordWrap', !settings.wordWrap),
    onNextView:
      file?.ready && drawnAs(file.path)
        ? () => {
            const next = VIEWS[(VIEWS.indexOf(file.view) + 1) % VIEWS.length] ?? 'edit';
            move(() => tabs.setView(file.id, next));
          }
        : undefined,
    onFind:
      file?.ready && file.view === 'rendered' && drawnAs(file.path) === 'markdown'
        ? () => text.current?.find()
        : undefined,
  });
  return {
    state,
    shown,
    file,
    settings,
    asked,
    answered: () => {
      setAsked(undefined);
      emptied();
    },
    close,
    copy,
    copyPath,
    menuOf,
    /** The rendered text shown, for its find. */
    text,
    line,
    setLine,
    outline: outline === 'open',
    toggleOutline: () => keepOutline(outline === 'open' ? undefined : 'open'),
    /** The source of `file`, at the line its rendered text is at. */
    editHere: ({ id }: FileTab) => tabs.edit(id, tabs.buffer(id)?.top.current),
    copyAll: ({ id }: FileTab) => {
      const all = tabs.buffer(id)?.model.getValue();
      if (all !== undefined) void copy(all, 'the whole file');
    },
  };
}
