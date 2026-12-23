import type { TreeRow } from '@mesa/core';
import { exited, FIXED_SHORTCUTS, GENERAL_PROJECT } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useBotsTourContext } from '@/features/bots/tour/useBotsTour';
import { useBotsContext } from '@/features/bots/useBots';
import type { LogsActions } from '@/features/logs/local/useSessionLogs';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { focusPane, focusSession } from './paneFocus';
import { SIDE_PANELS, type SidePanelId } from './sidePanels';
import { useCoordinates } from './useCoordinates';
import { usePaneLayout } from './usePaneLayout';
import type { useSidePanel } from './useSidePanel';

/**
 * The selected session's side pane (CONTEXT.md, Side pane): the panels it can show, where the pane
 * sits, the keyboard's way between it and the session, and its keys: one per panel, Mod+J across,
 * Mod+Shift+M for the full width. `side` holds which panel is open.
 */
export function useSidePane(props: {
  row?: TreeRow;
  side: ReturnType<typeof useSidePanel>;
  logs?: LogsActions;
  /** The session shows as a chat, which has what was shared with it above its messages. */
  chat?: boolean;
}) {
  const { row, side, logs } = props;
  const coordinates = useCoordinates(row?.id, row?.lastState.state);
  const layout = usePaneLayout(
    row?.managed && row.project !== GENERAL_PROJECT ? row.project : undefined,
  );
  const session = useRef<HTMLDivElement>(null);
  const pane = useRef<HTMLElement>(null);
  const bot = useBotsContext()?.ofSession(row?.id);
  const facts = row && { row, coordinates, bot, logs };
  // A chat has the shared conversation in it: the panel waits for the terminal.
  const inChat = (panel?: SidePanelId) => Boolean(props.chat) && panel === 'shared';
  const open = row && !inChat(side.open) ? side.open : undefined;
  const available = SIDE_PANELS.filter(
    (panel) => facts && !inChat(panel.id) && panel.available(facts),
  );
  /** The switch's panels; the open one stays listed while what it needs is read again. */
  const listed = SIDE_PANELS.filter((panel) => available.includes(panel) || panel.id === open).map(
    (panel) => ({ ...panel, ...(facts && panel.face?.(facts)) }),
  );
  const alerts = Object.fromEntries(
    available.map((panel) => [panel.id, facts && panel.alert?.(facts)]),
  ) as Partial<Record<SidePanelId, string>>;
  const covers = Boolean(open) && (layout.full || layout.narrow);

  // Asked for, then done once the panel is drawn or the session is no longer covered.
  const [asked, ask] = useState<{ to: 'session' | 'pane' }>();
  useEffect(() => {
    if (asked?.to === 'session') focusSession(session.current);
    else if (asked) focusPane(pane.current);
  }, [asked]);
  // The session is inert under the pane: a keyboard left there, or nowhere, goes to the pane.
  useEffect(() => {
    const held = document.activeElement;
    if (covers && (!held || held === document.body || session.current?.contains(held)))
      focusPane(pane.current);
  }, [covers]);

  // A bot's chat opens with its panel beside it, once: closed, it stays closed. A narrow window's
  // pane would cover the chat.
  const greets = Boolean(bot && row?.managed && row.home && !side.current && !layout.narrow);
  const greet = useEffectEvent(() => side.show('bot'));
  useEffect(() => {
    if (greets) greet();
  }, [greets]);
  // So does a terminal that goes on from a share: the shared conversation is nowhere else in it.
  const shares = Boolean(
    row?.managed &&
      row.shareFiles &&
      !exited(row) &&
      !props.chat &&
      !side.current &&
      !layout.narrow,
  );
  const share = useEffectEvent(() => side.show('shared'));
  useEffect(() => {
    if (shares) share();
  }, [shares]);
  // The bots tour is in that panel: it opens there also when the panel was closed before.
  const touring = Boolean(useBotsTourContext()?.stepOf(bot?.name) && row?.managed && row.home);
  useEffect(() => {
    if (touring) greet();
  }, [touring]);

  const show = (panel: SidePanelId) => {
    side.show(panel);
    ask({ to: 'pane' });
  };
  const toSession = () => {
    if (layout.full) layout.setFull(false);
    if (layout.narrow) side.hide();
    ask({ to: 'session' });
  };
  const close = () => {
    side.close();
    ask({ to: 'session' });
  };
  /** Across to the other: a pane put away in a narrow window comes back, a closed one stays closed. */
  const cross = () => {
    if (open && pane.current?.contains(document.activeElement)) toSession();
    else if (side.current?.kept.length) show(side.current.panel);
  };
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    // Command only: a terminal's own Ctrl+J is a new line.
    if (event.repeat || !event.metaKey) return;
    const keys: (readonly [string, () => void])[] = [
      ...available.map((panel) => [panel.shortcut, () => show(panel.id)] as const),
      [FIXED_SHORTCUTS.focusPane, cross],
      ...(open ? [[FIXED_SHORTCUTS.fullPane, () => layout.setFull(!layout.full)] as const] : []),
    ];
    const key = keys.find(([shortcut]) => pressed(event, shortcut));
    if (!key) return;
    event.preventDefault();
    key[1]();
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);

  const last = side.current?.panel;
  const first = available.find((panel) => panel.id === last) ?? available[0];
  return {
    session,
    pane,
    open,
    listed,
    alerts,
    layout,
    covers,
    /** Shows a panel from the switch or the menu: the keyboard stays where it is. */
    pick: side.show,
    toSession,
    close,
    /** The session bar's button, none with no panel to show. */
    button: first && {
      open: Boolean(open),
      left: layout.left,
      alert: open ? undefined : Object.values(alerts).find(Boolean),
      toggle: () => (open ? side.close() : side.show(first.id)),
    },
  };
}

export type SidePaneView = ReturnType<typeof useSidePane>;
