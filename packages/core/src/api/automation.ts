import type { Agent } from '../agents/names.js';

export type ApiFlow = {
  endpoint: '/health' | '/ready';
  map: 'ok' | 'retried';
  onTrue: Branch;
  onFalse: Branch;
  steps?: ApiFlowStep[];
};
type Branch = 'pass' | 'fail' | 'verify' | 'steps';
type Method = 'GET' | 'POST';
/** One call to a mock example. `{value}` in its path is what the call before it mapped. */
export type ApiFlowStep = {
  method: Method;
  path: string;
  map: string;
  equals: string;
  onTrue: StepBranch;
  onFalse: StepBranch;
  /** The most times `again` repeats this call in one run. Left out, 10. */
  repeat?: number;
};
/** `again` sends the same call with the value it just mapped. */
type StepBranch = 'next' | 'pass' | 'fail' | 'again';
/** What a flow call matches. Mesa masks its body before saving it. */
export type ApiMockExample = { method: Method; path: string; status: number; body: unknown };
type Diagnosis = {
  agent: Agent;
  input: {
    statuses: (number | null)[];
    mapped: boolean | null;
    branch: Branch | null;
    verification: number | null;
    steps?: { status: number | null; unmatched: boolean; branch: StepBranch | null }[];
  };
  output: 'route' | 'example' | 'mapping' | 'transport' | 'unavailable' | 'cancelled';
};
type Attempt = { status: number | null; ok: boolean | null; passed: boolean };
export type ApiMonitorSettings = {
  seconds: number;
  retries: number;
  route: ApiFlow['endpoint'] | '/missing';
  example: { ok: boolean; failFirst: number };
  flow: ApiFlow;
  examples?: ApiMockExample[];
  keepRuns?: number;
};
type Notification = 'failed' | 'recovered' | null;
/** Checks passed over while the Mac slept or nothing ran them, and when the first was due. */
type Gap = { runs: number; from: number };
export type ApiMonitorRun = Omit<ApiMonitorSettings, 'seconds' | 'examples' | 'keepRuns'> & {
  id: string | null;
  at: number;
  /** What was missed just before this run. */
  gap?: Gap;
  attempts: Attempt[];
  mapped: boolean | null;
  branch: Branch | null;
  verification: Attempt | null;
  steps?: (Pick<ApiFlowStep, 'method' | 'path'> & {
    input: string;
    status: number | null;
    unmatched: boolean;
    canAddExample?: boolean;
    value: string | null;
    branch: StepBranch | null;
  })[];
  diagnosis?: Diagnosis;
  cancelled: boolean;
  passed: boolean;
  transition?: Notification;
  notification: Notification;
};
export type ApiAutomation = {
  installed: boolean | null;
  notification: Notification;
  monitor: ApiMonitorSettings & {
    nextAt: number | null;
    missed: number;
    /** Missed checks that no run has reported yet. */
    gap?: Gap;
    requests: number;
    unmatched: number;
    lastCompletedPassed?: boolean | null;
    transitionAt?: number | null;
    history: ApiMonitorRun[];
  };
  webhook:
    | { state: 'listening'; url: string; until: number }
    | { state: 'captured'; id: string; at: number; ok: boolean; until?: number | null }
    | { state: 'unavailable' }
    | null;
  capture?: 'cancelled' | 'expired' | 'captured';
  replay?: Attempt;
  diagnosis?: Diagnosis & { id: string; retained?: boolean };
};
export type ApiAutomationAction =
  | { action: 'inspect' | 'pause' | 'forget' }
  | { action: 'resume' | 'run' | 'tick'; runId: string }
  | { action: 'capture'; runId: string; keepHours: number }
  | { action: 'diagnose'; id: string; agent: Agent; approved: true; runId: string }
  | { action: 'replay' | 'clear'; id: string }
  | ({ action: 'configure' } & ApiMonitorSettings);
