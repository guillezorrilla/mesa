// The System One backend (ADR-0019, 2026-10-05 amendment): Faro's questions over the System One
// wire format, which Jev (TypeSafe) and CLEF (Cloudflare Workers AI) both answer. Only the URL,
// the auth, the `model` id and Cloudflare's response envelope differ.

/** The hosted decision models Mesa can ask, by provider. */
export const SYSTEM_ONE_PROVIDERS = ['jev', 'clef'] as const;
export type SystemOneProvider = (typeof SYSTEM_ONE_PROVIDERS)[number];
