/** One skill as a project sees it: Mesa's (from the library) or the project's own. */
export type SkillRow = {
  name: string;
  source: 'mesa' | 'repo';
  enabled: boolean;
  description: string;
  /** With a project: whether Mesa's link to it is in the project (synced). */
  linked?: boolean;
};

/** What a sync did, per link: `<skill dir>/<name>`, relative to the project. */
export type SkillSync = {
  added: string[];
  removed: string[];
  kept: string[];
  /** An entry of the project's own where a Mesa skill would go: left alone. */
  conflicts: string[];
  /** Enabled names the library does not have. */
  unknown: string[];
};
