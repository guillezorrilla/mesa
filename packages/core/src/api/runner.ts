import type { ApiCollection, ApiConnection, ApiPair } from './library.js';

export type ApiRun = {
  collection: ApiCollection;
  variables: ApiPair[];
  folder: string;
  order: string[];
  captures: Record<string, string>;
  dataset?: { format: 'csv' | 'json' | 'ndjson' | 'xlsx'; text: string };
  /** Private values for `connection.origin` only, never saved or reported. */
  once?: ApiPair[];
  connection?: ApiConnection;
  /** Steps of an earlier report to send again. Mesa adds the ones that supply their values. */
  retry?: { row: number; requestIndex: number }[];
  load?: ApiLoad;
  bail: boolean;
  timeoutMs: number;
  runId: string;
};

export type ApiLoad = {
  users: number;
  durationMs: number;
  maxFailedPercent?: number;
  maxP95Ms?: number;
};

type LoadFigures = {
  requests: number;
  failed: number;
  p50Ms: number | null;
  p95Ms: number | null;
  p99Ms: number | null;
  maxMs: number | null;
};

export type ApiLoadReport = LoadFigures & {
  users: number;
  elapsedMs: number;
  /** Still waiting for an answer when the run ended. */
  unfinished: number;
  perSecond: number;
  byRequest: (LoadFigures & { requestIndex: number })[];
  failures: Record<string, number>;
  /** The limits this run went over. */
  broken: string[];
};

export type ApiRunReport = {
  load?: ApiLoadReport;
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
    /** Not sent, as a rule left it out or went past it. */
    skipped?: boolean;
    error?: 'request' | 'capture' | 'cancelled' | 'timeout' | 'condition' | 'limit';
  }[];
};
