// The ticket providers' ids and a ticket's id across them (CONTEXT.md, Tracker). A leaf module, so
// sources/links.ts can read ticket ids without importing every provider's row (providers.ts).

/** Every ticket provider's id; PROVIDERS has one row per id. */
export const PROVIDER_IDS = ['jira', 'github', 'clickup', 'linear'] as const;
export type ProviderId = (typeof PROVIDER_IDS)[number];
