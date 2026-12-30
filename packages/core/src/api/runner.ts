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
  /** Dataset rows to run, from 1. All when omitted. */
  rows?: number[];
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
    error?: 'request' | 'capture' | 'cancelled' | 'timeout';
  }[];
};
