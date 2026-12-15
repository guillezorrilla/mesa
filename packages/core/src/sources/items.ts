// An item a project imports (CONTEXT.md, Import): a Jira issue, a Confluence page, a Notion page,
// a ClickUp task or Doc page, a Linear issue, project or document, a GitHub issue, or a web
// page.

/** An imported Jira issue's title: its key, then its summary. */
export const jiraTitle = (key: string, summary: string) => `${key}: ${summary}`;

/**
 * The id an import of ticket `key` gives the item, which sessions started from it record: the
 * key, with an issue number's `#` made a folder (GitHub's owner/repo#12 is owner/repo/12).
 */
export const itemIdOfKey = (key: string) => key.replace('#', '/');

/** Where an item comes from: its folder under `raw/`, and its snapshots' `source`. */
export const ITEM_SOURCES = [
  'jira',
  'confluence',
  'notion',
  'clickup',
  'linear',
  'github',
  'web',
] as const;
export type ItemSource = (typeof ITEM_SOURCES)[number];
