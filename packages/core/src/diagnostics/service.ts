export type DiagnosticEvent = {
  id: string;
  at: string;
  session: string;
  agent: string;
  event: string;
};
export type DiagnosticReport = { events: DiagnosticEvent[]; total: number; limit: number };
