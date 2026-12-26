import type { CloudId } from '@mesa/core';

export type Cloud = {
  id: CloudId;
  name: string;
  /** Who runs it, as the pages say it. */
  short: string;
  /** Who may reach a machine there. */
  only: string;
  /** Reached through the cloud's gateway by whoever is signed in, not from one address. */
  gateway?: true;
  /** What else to know of a way to pay there. */
  payNote?: string;
};

/** The clouds Mesa makes a machine at, as `mesa machines create` knows them. */
export const CLOUDS: Record<CloudId, Cloud> = {
  google: {
    id: 'google',
    name: 'Google Cloud',
    short: 'Google',
    only: "Google's own gateway",
    gateway: true,
    payNote:
      'Closed one before? You can usually open it again there, or add a new one. Not one of a free trial that ended, nor one whose payments profile was closed.',
  },
  aws: { id: 'aws', name: 'Amazon Web Services', short: 'Amazon', only: "this Mac's address" },
  azure: { id: 'azure', name: 'Microsoft Azure', short: 'Microsoft', only: "this Mac's address" },
};
