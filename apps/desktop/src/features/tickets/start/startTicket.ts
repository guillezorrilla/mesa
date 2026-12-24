import type { ListedTicket } from '@mesa/core';

/** The ticket a session starts from. */
export type StartTicket = Pick<
  ListedTicket,
  'id' | 'key' | 'site' | 'provider' | 'url' | 'summary' | 'mine'
> & {
  /** The id of the Tracker scope it is in, which remembers the project it started in. */
  scope: string;
};
