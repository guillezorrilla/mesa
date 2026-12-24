import { type RefObject, useEffect, useState } from 'react';
import { flushSync } from 'react-dom';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { focusPanelBody } from '@/lib/keyboard/focusPanelBody';
import { useEditorSettings } from '../editor/useEditorSettings';
import type { FileTabs } from '../tabs/fileTabs';
import { type AnyTab, isFile } from '../tabs/tab';
import { useTabsState } from '../tabs/useFileTabs';
import { useOpenFile } from '../useOpenFile';
import { tabActions } from './tabActions';
import { useAreaKeys } from './useAreaKeys';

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
}) {
  const { tabs, project } = props;
  const state = useTabsState(tabs);
  const { settings, save, saving } = useEditorSettings();
  const [asked, setAsked] = useState<AreaAsked>();
  const { clipboard } = usePlatform();
  const toast = useToast();
  const openFile = useOpenFile();
  const shown = state.tabs.find((tab) => tab.id === state.active);
  const file = isFile(shown) ? shown : undefined;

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
  const close = async (ids: readonly string[]) => {
    const unsaved = await tabs.unsaved(ids);
    if (unsaved.length) setAsked({ kind: 'close', ids });
    else move(() => tabs.close(ids));
  };
  const copyPath = async (path: string) => {
    try {
      await clipboard.write(path);
      toast('Copied the path', 'confirmation');
    } catch (error) {
      toast(`Could not copy the path: ${String(error)}`);
    }
  };
  const menuOf = (tab: AnyTab) =>
    tabActions(tab, state.tabs, settings, {
      close: (ids) => void close(ids),
      setView: (view) => {
        tabs.show(tab.id);
        tabs.setView(tab.id, view);
      },
      openOutside: () => {
        if (!isFile(tab)) return;
        const { checkout, path } = tab;
        const view = tabs.buffer(tab.id)?.view.current;
        const line = view?.cursorState[0]?.position.lineNumber;
        void openFile(project, { checkout, path, line }, { in: 'external' }, () => undefined);
      },
      reload: () =>
        isFile(tab) && tab.dirty
          ? setAsked({ kind: 'reload', id: tab.id })
          : void tabs.reload(tab.id),
      copyPath: () => isFile(tab) && void copyPath(tab.path),
      rename: () => setAsked({ kind: 'rename', id: tab.id }),
      remove: () => setAsked({ kind: 'delete', id: tab.id }),
      save: (key, on) => !saving && void save(key, on),
    });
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
  });
  return { state, shown, file, settings, asked, setAsked, close, copyPath, menuOf };
}
