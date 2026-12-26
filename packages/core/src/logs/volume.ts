import type { CloudWarning } from './gcloud.js';

// How many entries the whole range holds (CONTEXT.md, Cloud Logs), not the page read: Cloud
// Monitoring's system metric logging.googleapis.com/log_entry_count, by severity and by service,
// over time, read with the same gcloud token as the metric counts. Only a query Monitoring can
// apply (env, projects, services, severity, the fields pane's clauses) is counted; any other is not,
// with why, and the Explorer counts the page instead.

/** The entries of a range: by severity and service, and over time with its errors. */
export type CloudVolume = {
  /** Counted by Cloud Monitoring over the whole range; false with `why` when not. */
  counted: boolean;
  why?: string;
  severities: { severity: string; count: number }[];
  /** By service, when services are named by the labels Monitoring keeps, with its count per severity. */
  services?: {
    project: string;
    name: string;
    kind: string;
    count: number;
    severities: Record<string, number>;
  }[];
  series: { start: string; count: number; errors: number }[];
  stepMs: number;
  warnings: CloudWarning[];
};
