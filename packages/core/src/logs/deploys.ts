import type { CloudWarning } from './gcloud.js';

// Deploys (CONTEXT.md, Cloud Logs): when each service shown got a new revision over a range, so a
// chart, an error group and Ask can say "did the deploy break it?". Cloud Run and App Engine list
// theirs (deploy-sources.ts); a GKE service's come from its entries (pod-deploys.ts).

/** A deploy: a new revision of `project`'s `service` at `at`, and who said so. */
export type CloudDeploy = {
  project: string;
  service: string;
  revision: string;
  at: string;
  /** Cloud Run's revisions, App Engine's versions, or a new GKE pod template first seen in the entries. */
  source: 'cloud-run' | 'app-engine' | 'logs';
};

/** The deploys of a range, oldest first, and a note for each source that could not be read. */
export type CloudDeploys = { deploys: CloudDeploy[]; notes: CloudWarning[] };
