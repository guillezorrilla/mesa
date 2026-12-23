// The share store in D1 (ADR-0041); its tables are migrations-shares/0001_shares.sql.
import type { D1 } from './installs-d1.js';
import type { Refused, ShareStore } from './shares.js';
import { nextDay, nextSweep, type ShareLimits } from './shares-limits.js';

/** What a write finds: the day's uploads so far, what is held, and the share it names, if any. */
type Found = {
  mine: number;
  mine_chars: number;
  all_uploads: number;
  all_chars: number;
  held: number;
  first_expiry: number | null;
  owner_hash: string | null;
  expires_at: number | null;
};

const used = (column: 'uploads' | 'chars', who: string) =>
  `COALESCE((SELECT ${column} FROM share_uploads WHERE day = ?1 AND who = ${who}), 0)`;

/** The state a write is judged by: ?1 the day, ?2 the address's hash, ?3 the share's id. */
const FOUND = `SELECT
  ${used('uploads', '?2')} AS mine, ${used('chars', '?2')} AS mine_chars,
  ${used('uploads', "''")} AS all_uploads, ${used('chars', "''")} AS all_chars,
  (SELECT chars FROM shares_held) AS held, (SELECT MIN(expires_at) FROM shares) AS first_expiry,
  (SELECT owner_hash FROM shares WHERE id = ?3) AS owner_hash,
  (SELECT expires_at FROM shares WHERE id = ?3) AS expires_at`;

/** True while ?4 more characters fit every cap, those of the share they replace given back. */
const fits = ({
  address,
  everyone,
  heldChars,
}: ShareLimits) => `${used('uploads', '?2')} < ${address.uploads}
  AND ${used('chars', '?2')} + ?4 <= ${address.chars}
  AND ${used('uploads', "''")} < ${everyone.uploads}
  AND ${used('chars', "''")} + ?4 <= ${everyone.chars}
  AND (SELECT chars FROM shares_held) + ?4
    - COALESCE((SELECT chars FROM shares WHERE id = ?3), 0) <= ${heldChars}`;

const create = (
  limits: ShareLimits,
) => `INSERT INTO shares (id, owner_hash, write_id, size, chars, created_at, expires_at, sealed)
  SELECT ?3, ?5, ?6, ?7, ?4, ?8, ?9, ?10 WHERE ${fits(limits)} RETURNING id`;

const replace = (
  limits: ShareLimits,
) => `UPDATE shares SET write_id = ?6, size = ?7, chars = ?4, expires_at = ?9, sealed = ?10
  WHERE id = ?3 AND owner_hash = ?5 AND expires_at > ?8 AND ${fits(limits)} RETURNING id`;

/** Counts the write for its address and for everyone, only when it went in. */
const COUNT = `INSERT INTO share_uploads (day, who, uploads, chars)
  SELECT ?1, w.who, 1, ?4 FROM (SELECT ?2 AS who UNION ALL SELECT '') AS w
  WHERE EXISTS (SELECT 1 FROM shares WHERE id = ?3 AND write_id = ?5)
  ON CONFLICT (day, who) DO UPDATE SET uploads = uploads + 1, chars = chars + excluded.chars`;

/** Why a write did not go in, from what its batch found. */
function refusal(
  found: Found,
  chars: number,
  now: number,
  { address, everyone }: ShareLimits,
): Refused {
  if (found.mine >= address.uploads || found.mine_chars + chars > address.chars)
    return { refused: 'daily_limit', scope: 'address', resetsAt: nextDay(now) };
  if (found.all_uploads >= everyone.uploads || found.all_chars + chars > everyone.chars)
    return { refused: 'daily_limit', scope: 'everyone', resetsAt: nextDay(now) };
  return { refused: 'store_full', resetsAt: nextSweep(Math.max(found.first_expiry ?? now, now)) };
}

/** The store over the Worker's binding. A write's caps are read, checked and counted in its one
 * batch, which D1 runs as a transaction, so uploads at the same moment cannot pass them together. */
export const d1Shares = (db: D1): ShareStore => ({
  write: async ({ id, ownerHash, replaces, sealed, size, who, expiresAt }, now, limits) => {
    const day = new Date(now).toISOString().slice(0, 10);
    const chars = sealed.length;
    const writeId = crypto.randomUUID();
    const [state, written] = await db.batch([
      db.prepare(FOUND).bind(day, who, id),
      db
        .prepare(replaces ? replace(limits) : create(limits))
        .bind(day, who, id, chars, ownerHash, writeId, size, now, expiresAt, sealed),
      db.prepare(COUNT).bind(day, who, id, chars, writeId),
    ]);
    if (written?.results?.length) return undefined;
    const found = state?.results?.[0] as Found;
    if (replaces && (found.expires_at ?? 0) <= now) return { refused: 'unknown_share' };
    if (replaces && found.owner_hash !== ownerHash) return { refused: 'unauthorized' };
    return refusal(found, chars, now, limits);
  },
  read: async (id, now) => {
    const [found] = await db.batch([
      db
        .prepare('SELECT sealed, expires_at FROM shares WHERE id = ?1 AND expires_at > ?2')
        .bind(id, now),
    ]);
    const row = found?.results?.[0] as { sealed: string; expires_at: number } | undefined;
    return row && { sealed: row.sealed, expiresAt: row.expires_at };
  },
  remove: async (id, ownerHash) => {
    const [found, removed] = await db.batch([
      db.prepare('SELECT 1 AS here FROM shares WHERE id = ?1').bind(id),
      db
        .prepare('DELETE FROM shares WHERE id = ?1 AND owner_hash = ?2 RETURNING id')
        .bind(id, ownerHash),
    ]);
    if (removed?.results?.length) return undefined;
    return { refused: found?.results?.length ? 'unauthorized' : 'unknown_share' };
  },
  held: async () => {
    const [found] = await db.batch([
      db
        .prepare('SELECT COUNT(*) AS shares, COALESCE(SUM(size), 0) AS bytes FROM shares WHERE ?1')
        .bind(1),
    ]);
    return found?.results?.[0] as { shares: number; bytes: number };
  },
  sweep: async (now) => {
    const today = new Date(now).toISOString().slice(0, 10);
    await db.batch([
      db.prepare('DELETE FROM shares WHERE expires_at <= ?1').bind(now),
      db.prepare('DELETE FROM share_uploads WHERE day < ?1').bind(today),
      db
        .prepare(
          'UPDATE shares_held SET chars = (SELECT COALESCE(SUM(chars), 0) FROM shares) WHERE ?1',
        )
        .bind(1),
    ]);
  },
});
