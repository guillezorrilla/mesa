// The numbers of Mesa's share store, all of them (ADR-0041). They keep abuse from filling the store
// or the day; the free plan is what keeps it from ever becoming a bill.

const DAY_MS = 24 * 60 * 60_000;

/**
 * One share as sealed, in bytes; core's SEALED_MAX is kept equal by hand. An upload of 450 KB took
 * 5 ms of the free plan's 10 on the deployed Broker, one of 700 KB 11.
 */
export const SHARE_MAX_BYTES = 500_000;
/** The least a sealed share can be: a 12-byte nonce and a 16-byte tag around something. */
export const SHARE_MIN_BYTES = 29;

/** How long a share is kept when its upload does not say, and at most, in days. */
export const DEFAULT_DAYS = 7;
export const MAX_DAYS = 30;

/** What one address, and everyone together, may upload in a UTC day; `chars` as stored. */
export const ADDRESS_DAY = { uploads: 20, chars: 10_000_000 };
export const EVERYONE_DAY = { uploads: 1000, chars: 40_000_000 };
/** What the store holds at once, in characters, under D1's 500 MB for one free database. */
export const HELD_MAX_CHARS = 400_000_000;

/** The daily sweep's minute past 00:00 UTC: wrangler.toml's cron says the same. */
const SWEEP_MS = 5 * 60_000;

/** When a UTC day's caps start again: the next midnight. */
export const nextDay = (now: number) => (Math.floor(now / DAY_MS) + 1) * DAY_MS;

/** The first sweep at or after `at`, which is when an expired share's room is free again. */
export const nextSweep = (at: number) => Math.ceil((at - SWEEP_MS) / DAY_MS) * DAY_MS + SWEEP_MS;

/** When a share of `days` days runs out. */
export const expiry = (now: number, days: number) => now + days * DAY_MS;
