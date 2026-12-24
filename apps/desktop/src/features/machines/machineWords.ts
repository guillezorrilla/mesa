import type { MachineStatus } from '@/lib/bridge/platform';

/** A connection's state in a person's words, and the colour of its dot. */
export const STATES = {
  connecting: { label: 'Connecting', dot: 'bg-state-waiting' },
  connected: { label: 'Connected', dot: 'bg-state-idle' },
  reconnecting: { label: 'Connecting', dot: 'bg-state-waiting' },
  away: { label: 'Not connected', dot: 'bg-state-failed' },
} satisfies Record<MachineStatus['state'], { label: string; dot: string }>;

/** Said when this Mac's own `mesa` gave none. */
export const NO_ANSWER = 'Mesa on this Mac did not answer.';
