// Sealed shares (ADR-0041): the routes that keep, serve, replace and remove one. The bytes are
// sealed on the Mac and the key never comes here. Nothing is logged, a share's id least of all.
import type { Env } from './broker.js';
import { callerKey, type Limit, networkOf } from './limit.js';
import { bearer, json } from './respond.js';
import {
  DEFAULT_DAYS,
  expiry,
  MAX_DAYS,
  SHARE_MIN_BYTES,
  type ShareLimits,
} from './shares-limits.js';
import { hmac, randomToken, sha256 } from './tokens.js';

export type Refused =
  | { refused: 'daily_limit'; scope: 'address' | 'everyone'; resetsAt: number }
  | { refused: 'store_full'; resetsAt: number }
  | { refused: 'unknown_share' | 'unauthorized' };

type Upload = {
  id: string;
  ownerHash: string;
  /** Whether it replaces the bytes of a share that is there, instead of making one. */
  replaces: boolean;
  /** The sealed bytes as base64url text, as D1 keeps them. */
  sealed: string;
  size: number;
  /** The uploader's address under a keyed hash that changes each day. */
  who: string;
  expiresAt: number;
};

/** Where shares are kept: D1 in the Worker (shares-d1.ts), SQLite in tests. */
export type ShareStore = {
  write: (upload: Upload, now: number, limits: ShareLimits) => Promise<Refused | undefined>;
  read: (id: string, now: number) => Promise<{ sealed: string; expiresAt: number } | undefined>;
  remove: (id: string, ownerHash: string) => Promise<Refused | undefined>;
  held: () => Promise<{ shares: number; bytes: number }>;
  /** Deletes expired shares and past days' counts, and sums what is held again. */
  sweep: (now: number) => Promise<void>;
};

/** What the routes need on a broker that keeps shares. */
export type SharesDeps = { store: ShareStore; uploads: Limit; views: Limit; now: () => Date };

export const SITE = 'https://mesaai.dev';
/** The addresses of the site whose page reads shares: `SITES` in rust/mesa-core's link.rs. */
const VIEWER_ORIGINS = [SITE, 'https://mesa-hq.pages.dev'];

/** Lets the page that asked read `answer`, when it is Mesa's, or the one SHARE_VIEWER_ORIGIN names. */
export function letViewerRead(answer: Response, request: Request, env: Env) {
  const viewers = env.SHARE_VIEWER_ORIGIN ? [env.SHARE_VIEWER_ORIGIN] : VIEWER_ORIGINS;
  const viewer = viewers.find((origin) => origin === request.headers.get('origin'));
  if (viewer) answer.headers.set('access-control-allow-origin', viewer);
  answer.headers.set('vary', 'origin');
}
const ID = /^[\w-]{22}$/;

/** The request's bytes, or undefined past `max`, which stops reading there. */
async function bodyWithin(request: Request, max: number): Promise<Uint8Array | undefined> {
  if (Number(request.headers.get('content-length')) > max) return undefined;
  const reader = request.body?.getReader();
  if (!reader) return new Uint8Array();
  const chunks: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > max) {
      await reader.cancel();
      return undefined;
    }
    chunks.push(value);
  }
  const bytes = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.length;
  }
  return bytes;
}

/** `?days=`, the default without one, or undefined when it is not 1 to MAX_DAYS. */
function daysOf(url: URL) {
  const days = url.searchParams.get('days');
  if (days === null) return DEFAULT_DAYS;
  return /^\d{1,2}$/.test(days) && Number(days) >= 1 && Number(days) <= MAX_DAYS
    ? Number(days)
    : undefined;
}

/** A 429 that says when to try again, as a time and as Retry-After's seconds. */
function tooMany(error: string, resetsAt: number, now: number, scope?: string) {
  const answer = json(429, { error, ...(scope ? { scope } : {}), resetsAt: iso(resetsAt) });
  answer.headers.set('retry-after', String(Math.max(1, Math.ceil((resetsAt - now) / 1000))));
  return answer;
}

const iso = (at: number) => new Date(at).toISOString();

function refusedAnswer(refused: Refused, now: number) {
  if ('resetsAt' in refused) {
    const scope = refused.refused === 'daily_limit' ? refused.scope : undefined;
    return tooMany(refused.refused, refused.resetsAt, now, scope);
  }
  return json(refused.refused === 'unauthorized' ? 401 : 404, { error: refused.refused });
}

/** `POST /shares` and `PUT /shares/<id>`: the bytes kept under a new id, or under the same one. */
async function upload(
  request: Request,
  env: Env,
  deps: SharesDeps,
  limits: ShareLimits,
  existing?: { id: string; token: string },
) {
  const now = deps.now().getTime();
  const network = networkOf(callerKey(request));
  if (!env.SHARES_ADDRESS_KEY) return json(503, { error: 'not_configured' });
  if (!(await deps.uploads(network))) return tooMany('rate_limited', now + 60_000, now);
  const days = daysOf(new URL(request.url));
  if (days === undefined) return json(400, { error: 'bad_days', maxDays: MAX_DAYS });
  const bytes = await bodyWithin(request, limits.maxBytes);
  if (!bytes) return json(413, { error: 'too_large', maxBytes: limits.maxBytes });
  if (bytes.length < SHARE_MIN_BYTES) return json(400, { error: 'bad_request' });
  let id = existing?.id ?? randomToken(16);
  // `mesa share remove <id>` would read a leading dash as a flag.
  while (!existing && id.startsWith('-')) id = randomToken(16);
  const ownerToken = existing?.token ?? randomToken();
  const expiresAt = expiry(now, days);
  const refused = await deps.store.write(
    {
      id,
      ownerHash: await sha256(ownerToken),
      replaces: existing !== undefined,
      // The runtime's own encoder: a share at the cap has to fit the free plan's 10 ms of CPU.
      sealed: bytes.toBase64({ alphabet: 'base64url', omitPadding: true }),
      size: bytes.length,
      who: await hmac(env.SHARES_ADDRESS_KEY, `${iso(now).slice(0, 10)} ${network}`),
      expiresAt,
    },
    now,
    limits,
  );
  if (refused) return refusedAnswer(refused, now);
  return existing
    ? json(200, { id, expiresAt: iso(expiresAt) })
    : json(201, { id, ownerToken, expiresAt: iso(expiresAt) });
}

/** `GET /shares/<id>`: the sealed bytes, as a download only the viewer's page may read. */
async function view(request: Request, id: string, deps: SharesDeps) {
  const now = deps.now().getTime();
  if (!(await deps.views(networkOf(callerKey(request)))))
    return tooMany('rate_limited', now + 60_000, now);
  const share = await deps.store.read(id, now);
  if (!share) return json(404, { error: 'unknown_share' });
  return new Response(Uint8Array.fromBase64(share.sealed, { alphabet: 'base64url' }), {
    headers: {
      'content-type': 'application/octet-stream',
      'content-disposition': 'attachment; filename="mesa-share.bin"',
      'x-content-type-options': 'nosniff',
      'cross-origin-resource-policy': 'same-origin',
      // A share its person stopped or replaced is gone at the next look.
      'cache-control': 'no-store',
      'x-share-expires': iso(share.expiresAt),
      'access-control-expose-headers': 'x-share-expires',
    },
  });
}

async function route(
  request: Request,
  path: string,
  env: Env,
  deps: SharesDeps | undefined,
  limits: ShareLimits,
): Promise<Response> {
  const [, , id, extra] = path.split('/');
  const { method } = request;
  const off = env.SHARING === 'off';
  if (id === undefined && method === 'POST') {
    if (off) return json(503, { error: 'sharing_off' });
    return deps ? upload(request, env, deps, limits) : json(503, { error: 'not_configured' });
  }
  const token = bearer(request);
  if (id === undefined && method === 'GET') {
    const admin = env.SHARES_ADMIN_TOKEN;
    if (!deps || !admin) return json(503, { error: 'not_configured' });
    if (!token || (await sha256(token)) !== (await sha256(admin)))
      return json(401, { error: 'unauthorized' });
    return json(200, await deps.store.held());
  }
  if (extra !== undefined || !ID.test(id ?? '') || !['GET', 'PUT', 'DELETE'].includes(method))
    return json(404, { error: 'not_found' });
  if (off && method !== 'DELETE') return json(503, { error: 'sharing_off' });
  if (!deps) return json(503, { error: 'not_configured' });
  if (method === 'GET') return view(request, id as string, deps);
  if (!token) return json(401, { error: 'unauthorized' });
  if (method === 'PUT') return upload(request, env, deps, limits, { id: id as string, token });
  const now = deps.now().getTime();
  if (!(await deps.views(networkOf(callerKey(request)))))
    return tooMany('rate_limited', now + 60_000, now);
  const refused = await deps.store.remove(id as string, await sha256(token));
  return refused ? refusedAnswer(refused, now) : json(204);
}

/**
 * `/shares` routes: `POST /shares` keeps one, `GET|PUT|DELETE /shares/<id>` serves, replaces and
 * removes it, and `GET /shares` tells the Broker's owner how much is held. `SHARING=off` answers
 * uploads and views before D1 is touched, and leaves removal open. Only the viewer's page may read
 * an answer from a browser.
 */
export async function sharesRoute(
  request: Request,
  path: string,
  env: Env,
  deps: SharesDeps | undefined,
  limits: ShareLimits,
): Promise<Response> {
  const answer = await route(request, path, env, deps, limits).catch(() =>
    json(500, { error: 'store_failed' }),
  );
  if (request.method === 'GET') letViewerRead(answer, request, env);
  return answer;
}
