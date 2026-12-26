// The numbers of Mesa's share store, all of them (ADR-0041). They keep abuse from filling the store
// or the day; the free plan is what keeps it from ever becoming a bill. A company's own Broker may set
// others (docs/broker.md); Mesa's sets none.
import type { Env } from '../broker.js';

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

/** What one Broker's store takes. */
export type ShareLimits = {
  maxBytes: number;
  address: { uploads: number; chars: number };
  everyone: { uploads: number; chars: number };
  heldChars: number;
};

/** A row of D1 holds 2 MB, and a share's text is a third more than its bytes. */
const MAX_KB = 1400;
/** A database of D1 holds 10 GB on a paid plan; the rest is room for its indexes. */
const MAX_MB = 9000;
const MAX_UPLOADS = 1_000_000;

/** The limits `env` sets over Mesa's, or what is wrong with the first that cannot be. */
export function shareLimits(env: Env): ShareLimits | string {
  const wrong: string[] = [];
  const set = (name: string, most: number, unit: number, otherwise: number) => {
    const given = env[name];
    if (given === undefined) return otherwise;
    // A number in wrangler.toml arrives as one, and one from the dashboard as text.
    const n = /^\d{1,9}$/.test(String(given)) ? Number(given) : 0;
    if (n < 1 || n > most) wrong.push(`${name} must be a whole number from 1 to ${most}`);
    return n * unit;
  };
  const limits = {
    maxBytes: set('SHARE_MAX_KB', MAX_KB, 1000, SHARE_MAX_BYTES),
    address: {
      uploads: set('SHARE_ADDRESS_DAY_UPLOADS', MAX_UPLOADS, 1, ADDRESS_DAY.uploads),
      chars: set('SHARE_ADDRESS_DAY_MB', MAX_MB, 1_000_000, ADDRESS_DAY.chars),
    },
    everyone: {
      uploads: set('SHARE_EVERYONE_DAY_UPLOADS', MAX_UPLOADS, 1, EVERYONE_DAY.uploads),
      chars: set('SHARE_EVERYONE_DAY_MB', MAX_MB, 1_000_000, EVERYONE_DAY.chars),
    },
    heldChars: set('SHARE_HELD_MB', MAX_MB, 1_000_000, HELD_MAX_CHARS),
  };
  return wrong[0] ?? limits;
}

/** The daily sweep's minute past 00:00 UTC: wrangler.toml's cron says the same. */
const SWEEP_MS = 5 * 60_000;

/** When a UTC day's caps start again: the next midnight. */
export const nextDay = (now: number) => (Math.floor(now / DAY_MS) + 1) * DAY_MS;

/** The first sweep at or after `at`, which is when an expired share's room is free again. */
export const nextSweep = (at: number) => Math.ceil((at - SWEEP_MS) / DAY_MS) * DAY_MS + SWEEP_MS;

/** When a share of `days` days runs out. */
export const expiry = (now: number, days: number) => now + days * DAY_MS;
