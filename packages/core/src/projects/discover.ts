export type DiscoveredProject = {
  path: string;
  name: string;
  configured: boolean;
  registered: boolean;
  error?: string;
};

/** A folder that can be a project: what discovery says of it before the registry is asked. */
export type ProjectCandidate = Omit<DiscoveredProject, 'registered'>;
