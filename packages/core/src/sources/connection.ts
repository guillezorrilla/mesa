import { z } from 'zod';

const siteSchema = z.object({ id: z.string(), name: z.string(), url: z.string() });

/**
 * Sites with one row per id: Atlassian's accessible-resources lists a site once per product
 * (Jira, Confluence), with the same id.
 */
export const distinctSites = (sites: Site[]) =>
  sites.filter((site, at) => sites.findIndex((other) => other.id === site.id) === at);

/** One site (an Atlassian cloud site) a connection reaches. */
export type Site = z.infer<typeof siteSchema>;
/** The signed-in account, read from the source when shown. */
export type Account = { id: string; name: string; email?: string };
