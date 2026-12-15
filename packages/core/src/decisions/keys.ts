// The keys of the hosted decision models (#488): a TypeSafe key for Jev, a Cloudflare API token for
// CLEF. They live in the Keychain only, as source connections do (ADR-0014).

/** Who issues each key: TypeSafe (Jev) or Cloudflare (CLEF). */
export const KEY_PROVIDERS = ['typesafe', 'cloudflare'] as const;
export type KeyProvider = (typeof KEY_PROVIDERS)[number];

/** A key as Mesa shows it: whether it is set, when it was added, and its last 4 characters. */
export type KeyRow = { provider: KeyProvider; set: boolean; addedAt?: string; last4?: string };
