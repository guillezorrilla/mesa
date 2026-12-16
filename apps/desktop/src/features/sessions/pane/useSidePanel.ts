import type { NativeResponse } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import type { PanelTarget, SidePanelId } from './sidePanels';

/** One session's pane: the panel it shows, or showed last, and every panel it keeps mounted. */
export type PaneState = {
  panel: SidePanelId;
  open: boolean;
  /** The panels opened since the pane was: each stays as it was while another shows. */
  kept: readonly SidePanelId[];
  target: PanelTarget;
};

export type Panes = Record<string, PaneState | undefined>;

/** `pane` showing `panel`, on `target` when one is given. */
const showing = (
  pane: PaneState | undefined,
  panel: SidePanelId,
  target?: PanelTarget,
): PaneState => ({
  panel,
  open: true,
  kept: pane?.kept.includes(panel) ? pane.kept : [...(pane?.kept ?? []), panel],
  target: { ...pane?.target, ...target },
});

/**
 * Which panel the side pane shows for each session, one at a time. A session keeps its pane while
 * another is selected, and its panels while the pane shows another of them (SidePane keeps them
 * mounted, hidden), so going back finds each as it was; closing the pane lets them go. A request
 * from a terminal opens its panel once its session is the one selected.
 */
export function useSidePanel(selectedSession: string | undefined) {
  const [panes, setPanes] = useState<Panes>({});
  const [pending, setPending] = useState<{
    session: string;
    panel: SidePanelId;
    target: PanelTarget;
  }>();
  useEffect(() => {
    if (!pending || pending.session !== selectedSession) return;
    const { session, panel, target } = pending;
    setPanes((all) => ({ ...all, [session]: showing(all[session], panel, target) }));
    setPending(undefined);
  }, [pending, selectedSession]);
  const change = useCallback(
    (next: (pane: PaneState | undefined) => PaneState | undefined) => {
      if (selectedSession)
        setPanes((all) => ({ ...all, [selectedSession]: next(all[selectedSession]) }));
    },
    [selectedSession],
  );
  const current = selectedSession ? panes[selectedSession] : undefined;
  return {
    /** The selected session's open panel. */
    open: current?.open ? current.panel : undefined,
    /** The selected session's pane, once it was opened. */
    current,
    /** Every session's pane, the selected one's included. */
    panes,
    /** Shows `panel` beside the selected session, in place of any other. */
    show: (panel: SidePanelId) => change((pane) => showing(pane, panel)),
    /** Opens item `item` in the bot's panel beside the selected session. */
    showItem: (item: string) => change((pane) => showing(pane, 'bot', { botTarget: { item } })),
    /** Puts the selected session's pane away with its panels kept, to come back to. */
    hide: () => change((pane) => pane && { ...pane, open: false }),
    /** Closes the selected session's pane; only which panel it showed is remembered. */
    close: () => change((pane) => pane && { ...pane, open: false, kept: [], target: {} }),
    /** Opens Replies on `response` once its session is selected. */
    requestReview: (response: NativeResponse) =>
      setPending({
        session: response.session,
        panel: 'review',
        target: { reviewResponse: response },
      }),
    /** Opens Browser at `url` once `session` is selected. */
    requestBrowser: (session: string, url: string) =>
      setPending({ session, panel: 'browser', target: { browserTarget: { url } } }),
  };
}
