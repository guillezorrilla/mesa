/** A Jira field a ticket panel can show: built in (`components`) or custom (`customfield_10067`). */
export type JiraField = { id: string; name: string };

/** A Jira issue's fields, description, and every comment, the text as Markdown. */
export type JiraIssue = {
  key: string;
  summary: string;
  type?: string;
  status?: string;
  /** Jira's status category: new (to do), indeterminate (in progress), or done. */
  category?: string;
  priority?: string;
  assignee?: { name: string; accountId?: string };
  reporter?: string;
  labels: string[];
  created?: string;
  updated?: string;
  description: string;
  comments: { author: string; created: string; markdown: string }[];
  /** The fields asked for by id, in that order, each value as text: null when it has none. */
  fields?: (JiraField & { value: string | null })[];
};
