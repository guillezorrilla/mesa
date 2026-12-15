import type { Facet } from './facets.js';
import type { CloudLogEntry } from './gcp.js';

// Errors mode (CONTEXT.md, Cloud Logs): the error groups Error Reporting keeps for each GCP
// project, read over its REST API with gcloud's access token; a project without Error Reporting
// data has its errors grouped here instead, from a Logging read.

export type CloudErrorGroup = {
  project: string;
  /** Error Reporting's group id, or for a group made here, its normalised message. */
  id: string;
  /** Its message's first line. */
  message: string;
  /** One whole occurrence, its stack too, cut to 4000 characters: what a fix starts from. */
  sample: string;
  count: number;
  firstSeen: string;
  lastSeen: string;
  services: string[];
  /** `new`: first seen in the range; `back`: a group marked resolved that came back. */
  badge: 'new' | 'back' | null;
  source: 'error-reporting' | 'logs';
  /** A group made here keeps a few of its entries as samples. */
  samples?: CloudLogEntry[];
  /** A group made here that Error Reporting also keeps: its id and its count over every env. */
  reported?: { id: string; count: number };
  /** From the entries read for it: counts over the range, its top message variants, its facets. */
  spark?: number[];
  variants?: { message: string; count: number }[];
  facets?: Facet[];
};

export { groupKey } from './error-merge.js';
