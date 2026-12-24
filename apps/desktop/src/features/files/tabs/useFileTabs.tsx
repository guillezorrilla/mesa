import {
  createContext,
  type ReactNode,
  use,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';
import { useEditorSettings } from '../editor/useEditorSettings';
import { useUnloadGuard } from '../useUnloadGuard';
import { createFileTabs, type FileTabs } from './fileTabs';
import { isFile } from './tab';

type Place = { key: string; project: string };
const PlacesContext = createContext<((place: Place) => FileTabs) | undefined>(undefined);

/**
 * Holds the open files of every place for as long as the app runs, so a project or a session is
 * found again as it was left, and closing the window asks while any of them is not saved.
 */
export function FileTabsRoot(props: {
  children: ReactNode;
  /** Whether any file, of any place, has edits that are not on disk. */
  onUnsaved?: (unsaved: boolean) => void;
}) {
  const call = useCall();
  const toast = useToast();
  const { settings } = useEditorSettings();
  const autosave = useRef(settings.autosave);
  useEffect(() => {
    autosave.current = settings.autosave;
  }, [settings.autosave]);
  const [dirty, setDirty] = useState(false);
  useUnloadGuard(dirty);
  const unsaved = useEffectEvent((next: boolean) => props.onUnsaved?.(next));
  useEffect(() => unsaved(dirty), [dirty]);
  const [places] = useState(() => new Map<string, FileTabs>());
  const tabsOf = ({ key, project }: Place) => {
    const held = places.get(key);
    if (held) return held;
    const made = createFileTabs({
      key,
      project,
      call,
      tell: (message) => message && toast(message.text, message.tone, message.link),
      autosave: () => autosave.current,
    });
    made.subscribe(() =>
      setDirty(
        [...places.values()].some((tabs) =>
          tabs.state().tabs.some((tab) => isFile(tab) && tab.dirty),
        ),
      ),
    );
    places.set(key, made);
    return made;
  };
  return <PlacesContext value={tabsOf}>{props.children}</PlacesContext>;
}

/** Finds the open files of any place: a project's page, or a session. */
export function useFileTabsOf() {
  const tabsOf = use(PlacesContext);
  if (!tabsOf) throw new Error('useFileTabsOf is used outside FileTabsRoot');
  return tabsOf;
}
export const useFileTabs = (place: Place) => useFileTabsOf()(place);

/** What `tabs` holds now. */
export const useTabsState = (tabs: FileTabs) => useSyncExternalStore(tabs.subscribe, tabs.state);

/** The buffer of the file `id`, once it is read. */
export const useFileBuffer = (tabs: FileTabs, id: string) =>
  useSyncExternalStore(tabs.subscribe, () => tabs.buffer(id));

/** Whether leaving now would lose edits of `tabs`. */
export const useFilesHeld = (tabs: FileTabs) => useSyncExternalStore(tabs.subscribe, tabs.holds);
