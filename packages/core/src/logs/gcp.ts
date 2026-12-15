export type { CloudWarning } from './gcloud.js';

// Cloud Logs (CONTEXT.md, Cloud Logs; ADR-0033): the profile's Google Cloud Logging entries, read
// with the person's own `gcloud`, an argv and never a shell, so Mesa holds no Google token. Each
// env is a Logging filter kept in the profile's config.yaml (gcp-config.ts).

export type CloudLogEntry = {
  /** The GCP project it was read from. */
  project: string;
  /** Its insertId, unique in the GCP project: what Ask cites. */
  id: string;
  time: string;
  /** As Logging gives it: `ERROR`, `WARNING`, `INFO`, `DEFAULT`, ... */
  severity: string;
  /** Its GKE container, Cloud Run service or App Engine module (or the configured label); null when none. */
  service: string | null;
  message: string;
  trace: string | null;
  /** Its JSON payload's top-level scalar context fields (a company, user, URI or status): facets. */
  fields: Record<string, string>;
};
