import type { Account, Site } from './connection.js';
import type { SourceId } from './sources.js';

/**
 * One source as `mesa sources list` shows it: connected once it has a Connection, healthy or not.
 * The account is read live from the source, and left out when that read fails.
 */
export type SourceRow = {
  id: SourceId;
  label: string;
  connected: boolean;
  status: 'connected' | 'needs-reconnect' | 'disconnected';
  account?: Account;
  sites?: Site[];
};
