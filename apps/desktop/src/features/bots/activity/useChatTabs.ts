import { useState } from 'react';

/** A run of a rule, opened beside its bot's Home chat. */
export type RunTab = {
  id: string;
  name: string;
  /** How it ended. */
  note?: string;
};
type Tabs = { open: readonly RunTab[]; shown?: string };
const NONE: Tabs = { open: [] };

/**
 * The runs open as tabs beside the chat of `selected`, each session its own, and which of them
 * shows: none is the chat itself.
 */
export function useChatTabs(selected: string | undefined) {
  const [all, setAll] = useState<Record<string, Tabs>>({});
  const tabs = all[selected ?? ''] ?? NONE;
  const change = (session: string, next: (tabs: Tabs) => Tabs) =>
    setAll((each) => ({ ...each, [session]: next(each[session] ?? NONE) }));
  return {
    tabs: tabs.open,
    shown: tabs.open.find(({ id }) => id === tabs.shown),
    /** Opens `run` beside the chat of `session`; with none, shows that chat. */
    open: (session: string, run?: RunTab) =>
      change(session, ({ open }) => ({
        open: !run || open.some(({ id }) => id === run.id) ? open : [...open, run],
        shown: run?.id,
      })),
    /** Shows tab `id`, or the chat itself. */
    show: (id?: string) => selected && change(selected, ({ open }) => ({ open, shown: id })),
    close: (id: string) =>
      selected &&
      change(selected, ({ open, shown }) => ({
        open: open.filter((each) => each.id !== id),
        shown: shown === id ? undefined : shown,
      })),
  };
}
export type ChatTabs = ReturnType<typeof useChatTabs>;
