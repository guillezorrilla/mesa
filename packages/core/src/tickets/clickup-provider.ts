import type { ProviderTicket } from './provider.js';

/** A ClickUp task whole, as its ticket panel shows it. */
export type ClickupDetail = {
  key: string;
  summary: string;
  status: string;
  category: ProviderTicket['category'];
  /** The status's color in ClickUp, hex. */
  color?: string;
  /** The first assignee, as every panel names one. */
  assignee?: { name: string; accountId: string };
  assignees: { name: string; accountId: string }[];
  /** Urgent, High, Normal or Low, and its flag's color. */
  priority?: string;
  priorityColor?: string;
  /** Its tags, with their colors. */
  labels: { name: string; color?: string }[];
  /** Its due date, ISO 8601. */
  due?: string;
  /** Where it is: its Space, Folder (when not hidden) and List. */
  path: string[];
  /** The task it is a subtask of. */
  parent?: { key: string; summary: string };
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
