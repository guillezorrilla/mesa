import { CircleCheck, CircleX, MessageSquare } from 'lucide-react';

/** My last verdict on a pull request, in words. */
export const I_SAID = {
  approved: 'You approved it',
  changes: 'You asked for changes',
  commented: 'You commented',
} as const;

/** The same as a badge, on its own. */
export const MY_ANSWER = {
  approved: { text: 'You approved', icon: CircleCheck, tone: 'bg-state-idle/15 text-state-idle' },
  changes: { text: I_SAID.changes, icon: CircleX, tone: 'bg-state-failed/15 text-state-failed' },
  commented: {
    text: I_SAID.commented,
    icon: MessageSquare,
    tone: 'bg-state-working/15 text-state-working',
  },
} as const;

/** Anyone's. */
export const VERDICT_SAID = {
  approved: { text: 'Approved', tone: 'text-state-idle' },
  changes: { text: 'Asked for changes', tone: 'text-state-failed' },
  commented: { text: 'Commented', tone: 'text-muted-foreground' },
} as const;
