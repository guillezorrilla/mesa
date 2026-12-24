import type { GitGraphCommit } from '@mesa/core';

/** What a commit's changes are read against: its parent, or for a first commit Mesa's name for nothing. */
export const baseOf = ({ parents }: GitGraphCommit) => parents[0] ?? ':root';
