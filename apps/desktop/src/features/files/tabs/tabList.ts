import {
  type AnyTab,
  type FileTab,
  type FileTarget,
  isFile,
  keepTabs,
  restoredTabs,
  type TabsState,
} from './tab';

/** The most file tabs at once: past it the saved one looked at longest ago closes. */
const MOST_TABS = 20;

/** Which tabs one place has open and in what order they were looked at, kept under `key`. */
export function createTabList(key: string) {
  const listeners = new Set<() => void>();
  let state = restoredTabs(key);
  /** Every tab, the one shown last first. */
  let recent = state.tabs.map((tab) => tab.id);
  if (state.active) recent = [state.active, ...recent.filter((id) => id !== state.active)];

  const set = (change: Partial<TabsState>) => {
    state = { ...state, ...change };
    keepTabs(key, state);
    for (const listener of listeners) listener();
  };
  const files = () => state.tabs.filter(isFile);
  const find = (id: string | undefined) => files().find((tab) => tab.id === id);
  return {
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    state: () => state,
    files,
    find,
    at: ({ checkout, path }: FileTarget) =>
      files().find((tab) => tab.path === path && tab.checkout === checkout),
    patch: (id: string, change: Partial<FileTab>) =>
      set({
        tabs: state.tabs.map((tab) => (tab.id === id && isFile(tab) ? { ...tab, ...change } : tab)),
      }),
    add: (tab: AnyTab) => {
      recent = [tab.id, ...recent];
      set({ tabs: [...state.tabs, tab], active: tab.id, hidden: undefined });
    },
    show: (id: string) => {
      recent = [id, ...recent.filter((each) => each !== id)];
      if (state.active !== id || state.hidden) set({ active: id, hidden: undefined });
    },
    /** Takes `ids` off; the tab shown is then the last one looked at of the rest. */
    remove: (ids: readonly string[]) => {
      recent = recent.filter((id) => !ids.includes(id));
      const tabs = state.tabs.filter((tab) => !ids.includes(tab.id));
      const active = tabs.some((tab) => tab.id === state.active) ? state.active : recent[0];
      set({ tabs, active });
    },
    hide: () => set({ hidden: true }),
    /** The tab shown before this one. */
    previous: () => recent[1],
    /** The tab to close for one more: none while there is room, or while every one has edits. */
    spare: () =>
      files().length < MOST_TABS
        ? undefined
        : [...recent].reverse().find((id) => {
            const tab = find(id);
            return tab && !tab.dirty && !tab.conflict;
          }),
    /** A file was written, made, renamed or deleted here. */
    wrote: () => set({ written: state.written + 1 }),
  };
}
