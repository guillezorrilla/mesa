import type { GhState } from '../git/gh.js';
import type { IdleDelivery } from '../sessions/input/idle-delivery.js';
import type { PrEvent, PrProblem } from './pr-events.js';

/** What `mesa pr-events` reports: whether forwarding is on, gh's state, and what is pending. */
export type PrEventList = {
  enabled: boolean;
  gh: GhState;
  events: PrEvent[];
  problems: PrProblem[];
};

/** One session's share of a delivery pass, with the ids of the events it forwarded, or held. */
export type PrEventDelivery = IdleDelivery & { events: string[] };

export type PrEventsDelivered = Omit<PrEventList, 'events' | 'enabled'> & {
  deliveries: PrEventDelivery[];
};
