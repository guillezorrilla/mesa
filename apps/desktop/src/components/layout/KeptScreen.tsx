import { Activity, type ReactNode, useState } from 'react';

/**
 * A screen that is as it was left when it is shown again: mounted from its first visit, then kept,
 * hidden and with its effects stopped, while another shows, so its scroll, its choices and what is
 * open in it stay. It ends with what holds it: another machine, or a restart.
 */
export function KeptScreen({ shown, children }: { shown: boolean; children: ReactNode }) {
  const [seen, setSeen] = useState(shown);
  if (shown && !seen) setSeen(true);
  return seen && <Activity mode={shown ? 'visible' : 'hidden'}>{children}</Activity>;
}
