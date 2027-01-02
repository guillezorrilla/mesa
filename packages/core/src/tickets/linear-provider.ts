import type { LinearCycle } from '../sources/linear-teams.js';
import type { TicketCategory } from './provider.js';

/** A Linear issue whole, as its ticket panel shows it. */
export type LinearDetail = {
  key: string;
  summary: string;
  status: string;
  category: TicketCategory;
  assignee?: { name: string; accountId: string };
  /** Linear's priority by name, such as Urgent or No priority. */
  priority: string;
  /** Its level: 0 (none), and 1 (urgent) to 4 (low). */
  priorityLevel: number;
  labels: { name: string; color?: string }[];
  cycle?: LinearCycle;
  estimate?: number;
  project?: string;
  team: string;
  /** Who opened it, and when (ISO 8601). */
  reporter?: string;
  created?: string;
  /** When it last changed (ISO 8601). */
  updated?: string;
  description: string;
  comments: { author: string; created: string; markdown: string }[];
  /** None: the fields a profile picks for every panel are Jira's. */
  fields?: undefined;
};
