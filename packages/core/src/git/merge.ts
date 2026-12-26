/** What merging a branch into a checkout did: its new head, or the files that conflicted. */
export type BranchMerge = { merged: true; head: string } | { merged: false; conflicts: string[] };
