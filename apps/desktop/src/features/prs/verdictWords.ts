/** My last verdict on a pull request, in words. */
export const I_SAID = {
  approved: 'You approved it',
  changes: 'You asked for changes',
  commented: 'You commented',
} as const;

/** Anyone's, beside the words of their review. */
export const VERDICT_SAID = {
  approved: { text: 'Approved', tone: 'text-state-idle' },
  changes: { text: 'Asked for changes', tone: 'text-state-failed' },
  commented: { text: 'Commented', tone: 'text-muted-foreground' },
} as const;
