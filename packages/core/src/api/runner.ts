import type { ApiCollection, ApiConnection, ApiPair } from './library.js';

export type ApiRun = {
  collection: ApiCollection;
  variables: ApiPair[];
  folder: string;
  order: string[];
  captures: Record<string, string>;
  dataset?: { format: 'csv' | 'json' | 'ndjson'; text: string };
  /** Private values for `connection.origin` only, never saved or reported. */
  once?: ApiPair[];
  connection?: ApiConnection;
  bail: boolean;
  timeoutMs: number;
  runId: string;
};

export type ApiRunReport = {
  state: 'passed' | 'failed' | 'bailed' | 'timeout' | 'cancelled';
  planned: number;
  failed: number;
  steps: {
    row: number;
    requestIndex: number;
    status?: number;
    statusView?: boolean;
    waitMs?: number;
    elapsedMs?: number;
    bytes?: number;
    outcomes: { label: string; passed: boolean }[];
    passed: boolean;
    error?: 'request' | 'capture' | 'cancelled' | 'timeout';
  }[];
};
