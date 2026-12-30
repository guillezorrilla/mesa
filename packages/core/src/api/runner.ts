import type { ApiCollection, ApiPair } from './library.js';

export type ApiRun = {
  collection: ApiCollection;
  variables: ApiPair[];
  folder: string;
  order: string[];
  captures: Record<string, string>;
  dataset?: { format: 'csv' | 'json'; text: string };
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
