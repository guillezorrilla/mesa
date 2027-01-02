import type { ProviderTicket } from './provider.js';

/** A GitHub issue whole, as its ticket panel shows it. */
export type GithubDetail = {
  key: string;
  summary: string;
  status: string;
  category: ProviderTicket['category'];
  /** The first assignee, as every panel names one. */
  assignee?: { name: string; accountId: string };
  assignees: { name: string; accountId: string }[];
  labels: { name: string; color?: string }[];
  milestone?: string;
  repository: string;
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
