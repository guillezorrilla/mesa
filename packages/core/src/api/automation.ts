import type { Agent } from '../agents/names.js';

export type ApiFlow = {
  endpoint: '/health' | '/ready';
  map: 'ok' | 'retried';
  onTrue: Branch;
  onFalse: Branch;
};
type Branch = 'pass' | 'fail' | 'verify';
type Attempt = { status: number | null; ok: boolean | null; passed: boolean };
export type ApiMonitorSettings = {
  seconds: number;
  retries: number;
  route: ApiFlow['endpoint'] | '/missing';
  example: { ok: boolean; failFirst: number };
  flow: ApiFlow;
};
type Notification = 'failed' | 'recovered' | null;
export type ApiMonitorRun = Omit<ApiMonitorSettings, 'seconds'> & {
  id: string | null;
  at: number;
  attempts: Attempt[];
  mapped: boolean | null;
  branch: Branch | null;
  verification: Attempt | null;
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
    requests: number;
    unmatched: number;
    lastCompletedPassed?: boolean | null;
    history: ApiMonitorRun[];
  };
  webhook:
    | { state: 'listening'; url: string; until: number }
    | { state: 'captured'; id: string; at: number; ok: boolean }
    | { state: 'unavailable' }
    | null;
  capture?: 'cancelled' | 'expired' | 'captured';
  replay?: Attempt;
  diagnosis?: {
    id: string;
    agent: Agent;
    input: {
      statuses: (number | null)[];
      mapped: boolean | null;
      branch: Branch | null;
      verification: number | null;
    };
    output: 'route' | 'example' | 'mapping' | 'transport' | 'unavailable' | 'cancelled';
  };
};
export type ApiAutomationAction =
  | { action: 'inspect' | 'pause' }
  | { action: 'resume' | 'run' | 'tick' | 'capture'; runId: string }
  | { action: 'diagnose'; id: string; agent: Agent; approved: true; runId: string }
  | { action: 'replay' | 'clear'; id: string }
  | ({ action: 'configure' } & ApiMonitorSettings);
