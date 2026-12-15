export type RepositoryInsight = {
  project: string;
  local: {
    source: 'git';
    observedAt: string;
    checkout: string;
    branch: string | null;
    head: string;
    changedFiles: number;
    worktrees: number;
    recent: { oid: string; subject: string; authoredAt: string }[];
  };
  pullRequests: {
    source: 'gh';
    observedAt: string;
    version?: string;
    availability: 'available' | 'missing' | 'unavailable';
    unavailableReason?: 'failed' | 'timeout' | 'invalid-data';
    searched: boolean;
    limited: boolean;
    matches: {
      number: number;
      title: string;
      url: string;
      state: 'OPEN' | 'CLOSED' | 'MERGED';
      isDraft: boolean;
      branch: string;
      updatedAt: string;
      mergedAt: string | null;
      closedAt: string | null;
      sessionIds: string[];
      linkedBy: 'branch-name';
    }[];
  };
};
