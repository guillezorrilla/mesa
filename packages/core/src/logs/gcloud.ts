import type { GcloudAction } from './gcloud-actions.js';

/** A GCP project that could not be read, while the others were, with the fix when one is known. */
export type CloudWarning = {
  project: string;
  message: string;
  fix?: string;
  action?: GcloudAction;
};
