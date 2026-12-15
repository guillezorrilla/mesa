import { z } from 'zod';
import { type ClickupViewInput, ClickupViewSchema } from './clickup-view.js';
import { type GithubViewInput, GithubViewSchema } from './github-view.js';
import { type JiraViewInput, JiraViewSchema } from './jira-view.js';
import { type LinearViewInput, LinearViewSchema } from './linear-view.js';

export { PROVIDER_IDS, type ProviderId } from './provider-id.js';

/** A view of any provider as tickets.yaml keeps it; one written before providers reads as Jira's. */
export const TicketViewSchema = z.preprocess(
  (v) => (v && typeof v === 'object' && !('provider' in v) ? { ...v, provider: 'jira' } : v),
  z.discriminatedUnion('provider', [
    JiraViewSchema,
    GithubViewSchema,
    ClickupViewSchema,
    LinearViewSchema,
  ]),
);
export type TicketView = z.infer<typeof TicketViewSchema>;

/**
 * What `mesa tickets views add` takes: a view of any provider, before its provider checks it;
 * one naming no provider is Jira's.
 */
export type ViewInput = JiraViewInput | GithubViewInput | ClickupViewInput | LinearViewInput;

/** A view's query without its name, as the Follow dialog's live count takes it (per provider). */
export type ViewQuery = ViewInput extends infer V
  ? V extends unknown
    ? Omit<V, 'name'>
    : never
  : never;
