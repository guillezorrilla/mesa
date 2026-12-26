import type { ManagedRow } from './rows.js';

/**
 * One of a parent's children (CONTEXT.md, Crew): its board row, the branch it works on, its newest
 * report that says something, and how many lines its checkout adds and removes from its base.
 */
export type CrewRow = ManagedRow & {
  branch: string | null;
  diff?: { added: number; removed: number };
};
