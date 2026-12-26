import { useEffect, useRef, useState } from 'react';
import { focusPane, focusSession } from '../paneFocus';

/** Moves the keyboard between the session and its side pane, which `covers` the session or not. */
export function usePaneFocus(covers: boolean) {
  const session = useRef<HTMLDivElement>(null);
  const pane = useRef<HTMLElement>(null);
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
  return { session, pane, ask };
}
