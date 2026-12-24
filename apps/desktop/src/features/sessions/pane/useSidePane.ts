import type { TreeRow } from '@mesa/core';
import { exited, FIXED_SHORTCUTS } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useBotsTourContext } from '@/features/bots/tour/useBotsTour';
import { useBotsContext } from '@/features/bots/useBots';
import type { LogsActions } from '@/features/logs/local/useSessionLogs';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { focusPane, focusSession } from './paneFocus';
import { panelOf, projectOf, SIDE_PANELS, type SidePanelId } from './sidePanels';
import { useCoordinates } from './useCoordinates';
import { usePaneLayout } from './usePaneLayout';
import type { useSidePanel } from './useSidePanel';

/**
 * The selected session's side pane (CONTEXT.md, Side pane): the panels it can show, where the pane
 * sits, the keyboard's way between it and the session, and its keys: one per panel, Mod+P to find a
 * file, Mod+J across, Mod+Shift+M for the full width. `side` holds what is open.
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
  const session = useRef<HTMLDivElement>(null);
  const pane = useRef<HTMLElement>(null);
  const bot = useBotsContext()?.ofSession(row?.id);
  const facts = row && { row, coordinates, bot, logs };
  // A chat has the shared conversation in it: the panel waits for the terminal.
  const inChat = (panel?: SidePanelId) => Boolean(props.chat) && panel === 'shared';
  const column = row && !inChat(side.open) ? side.open : undefined;
  const area = Boolean(row) && side.area;
  const layout = usePaneLayout(row && projectOf(row), {
    area,
    column: Boolean(column),
    list: column === 'files',
  });
  // A slim window shows one of the two: what is read, until it is put away.
  const open = layout.slim && area ? undefined : column;
  const available = SIDE_PANELS.filter(
    (panel) => facts && !inChat(panel.id) && panel.available(facts),
  );
  /** What shows, in the column and in the file area. */
  const shown = [open, area ? side.tool : undefined].filter((id) => id !== undefined);
  /** The column's icons; an open one stays listed while what it needs is read again. */
  const listed = SIDE_PANELS.filter(
    (panel) => available.includes(panel) || shown.includes(panel.id),
  ).map((panel) => ({ ...panel, ...(facts && panel.face?.(facts)) }));
  const alerts = Object.fromEntries(
    available.map((panel) => [panel.id, facts && panel.alert?.(facts)]),
  ) as Partial<Record<SidePanelId, string>>;
  const covers = (Boolean(open) || area) && (layout.full || layout.narrow);

  // Asked for, then done once the panel is drawn or the session is no longer covered.
  const [asked, ask] = useState<{ to: 'session' | 'pane' | 'area' | 'column' }>();
  useEffect(() => {
    if (asked?.to === 'session') focusSession(session.current);
    else if (asked) focusPane(pane.current, asked.to === 'pane' ? undefined : asked.to);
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

  /** Shows a panel; a slim window has no room for the column beside the file area. */
  const pick = (panel: SidePanelId) => {
    side.show(panel);
    if (layout.slim && area && panelOf(panel).place === 'column') side.files.hide();
  };
  const show = (panel: SidePanelId) => {
    pick(panel);
    ask({ to: panelOf(panel).place });
  };
  const findFile = () => {
    side.findFile();
    if (layout.slim && area) side.files.hide();
  };
  const canFind = available.some(({ id }) => id === 'files');
  const toSession = () => {
    if (layout.full) layout.setFull(false);
    if (layout.narrow) side.hide();
    ask({ to: 'session' });
  };
  /** Closes the column, or puts the file area away: the keyboard goes to what is left. */
  const close = () => {
    side.close();
    ask({ to: area ? 'area' : 'session' });
  };
  const closeArea = () => {
    side.files.hide();
    ask({ to: column ? 'column' : 'session' });
  };
  /** Across to the other: a pane put away in a narrow window comes back, a closed one stays closed. */
  const cross = () => {
    if (pane.current?.contains(document.activeElement)) toSession();
    else if (open || area) ask({ to: 'pane' });
    else if (side.files.state().tabs.length) {
      const { active } = side.files.state();
      if (active) side.files.show(active);
      ask({ to: 'area' });
    } else if (side.current?.kept.length) show(side.current.panel);
  };
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    // Command only: a terminal's own Ctrl+J is a new line.
    if (event.repeat || !event.metaKey) return;
    const keys: (readonly [string, () => void])[] = [
      ...available.map((panel) => [panel.shortcut, () => show(panel.id)] as const),
      [FIXED_SHORTCUTS.focusPane, cross],
      ...(canFind ? [[FIXED_SHORTCUTS.goToFile, findFile] as const] : []),
      ...(open || area
        ? [[FIXED_SHORTCUTS.fullPane, () => layout.setFull(!layout.full)] as const]
        : []),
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
  const columns = available.filter(({ place }) => place === 'column');
  const first = columns.find((panel) => panel.id === last) ?? columns[0];
  return {
    session,
    pane,
    /** The column's panel. */
    open,
    area,
    shown,
    listed,
    alerts,
    layout,
    covers,
    /** Shows a panel from the switch or the menu: the keyboard stays where it is. */
    pick,
    toSession,
    close,
    closeArea,
    /** To find a file by its name, none for a session with no files. */
    findFile: canFind ? findFile : undefined,
    /** Back to the column where a slim window has the file area over it. */
    toColumn: layout.slim && area && first ? () => show(first.id) : undefined,
    /** The session bar's button, none with no panel to show. */
    button: first && {
      open: Boolean(open),
      left: layout.left,
      alert: open ? undefined : Object.values(alerts).find(Boolean),
      toggle: () => (open ? side.close() : pick(first.id)),
    },
  };
}

export type SidePaneView = ReturnType<typeof useSidePane>;
