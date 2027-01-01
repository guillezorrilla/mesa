import type { TreeRow } from '@mesa/core';
import {
  FIXED_SHORTCUTS,
  inTurn,
  reviewable,
  type SESSION_VIEWS,
  switchable,
} from '@mesa/core/browser';
import { useEffect, useEffectEvent, useState } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useRun } from '@/lib/calls/useCommand';
import { readKept, useKept } from '@/lib/keptValue';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import type { SessionAct } from '../../useSessionAct';

type SessionView = (typeof SESSION_VIEWS)[number];
/** What the view control shows: Chat is Structured view for a session that switches. */
export type ShownView = 'terminal' | 'chat';

const viewKey = (id: string) => `mesa.sessionView.${id}`;

/**
 * How the selected session shows, Terminal or Chat. A live agent session's view is its own
 * (ADR-0029): choosing switches its agent between Terminal and Structured (shown as Chat), with
 * `switching` set meanwhile, and mid-turn it asks first (`asking`, then `confirm` or `cancel`).
 * Another session, such as a Code Mode one this Claude Code cannot restart (`row.chat`), only
 * changes what shows: a choice kept per session on this machine, which one resumed from it takes
 * over, else the profile's `fallback`. One with no transcript Mesa reads shows only its Terminal.
 * Cmd+Shift+J toggles it.
 */
export function useSessionView(row: TreeRow | undefined, fallback: SessionView, act: SessionAct) {
  const run = useRun();
  const switches = Boolean(row && switchable(row));
  const available = Boolean(row && reviewable(row));
  const [kept, keep] = useKept(row ? viewKey(row.id) : undefined);
  const resumedFrom = row?.managed ? row.resumedFrom : undefined;
  const inherited = kept ?? (resumedFrom && readKept(viewKey(resumedFrom)));
  // Kept under its own id too, for the session resumed from this one.
  const inherit = useEffectEvent(() => {
    if (kept === undefined && inherited) keep(inherited);
  });
  useEffect(() => {
    if (resumedFrom) inherit();
  }, [resumedFrom]);
  const [switching, setSwitching] = useState<ShownView>();
  const [asking, setAsking] = useState<ShownView>();
  // One that stopped, such as a closed chat of a bot, goes on showing the view it had.
  const chosen = inherited ?? (row?.managed && row.view === 'structured' ? row.view : fallback);
  const view: ShownView = switches
    ? row?.managed && row.view === 'structured'
      ? 'chat'
      : 'terminal'
    : available && (chosen === 'chat' || chosen === 'structured')
      ? 'chat'
      : 'terminal';
  const switchTo = (next: ShownView, interrupt = false) => {
    if (!row) return;
    setAsking(undefined);
    setSwitching(next);
    const to = next === 'chat' ? 'structured' : 'terminal';
    // Cleared once the look after it ends, so the control never shows the old view in between.
    void act(async () =>
      warningOf(await run('sessions.view', { id: row.id, view: to, interrupt })),
    ).finally(() => setSwitching(undefined));
  };
  const choose = (next: ShownView) => {
    if (!switches) return keep(next);
    if (next === view || switching) return;
    if (row && inTurn(row)) setAsking(next);
    else switchTo(next);
  };
  const toggle = useEffectEvent(() => {
    if (available) choose(view === 'chat' ? 'terminal' : 'chat');
  });
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.repeat || !pressed(event, FIXED_SHORTCUTS.toggleChat)) return;
      event.preventDefault();
      toggle();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);
  return {
    view: switching ?? view,
    available,
    switching: Boolean(switching),
    asking,
    choose,
    confirm: () => asking && switchTo(asking, true),
    cancel: () => setAsking(undefined),
  };
}
