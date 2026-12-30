/** Only the loopback health example crosses the local monitor boundary. */
export type ApiMonitorSettings = {
  seconds: number;
  retries: number;
  route: '/health' | '/missing';
  example: { ok: boolean; failFirst: number };
};
type Notification = 'failed' | 'recovered' | null;
export type ApiMonitorRun = Omit<ApiMonitorSettings, 'seconds'> & {
  at: number;
  attempts: { status: number | null; ok: boolean | null; passed: boolean }[];
  passed: boolean;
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
    history: ApiMonitorRun[];
  };
};
export type ApiAutomationAction =
  | { action: 'inspect' | 'resume' | 'pause' | 'run' | 'tick' }
  | ({ action: 'configure' } & ApiMonitorSettings);
