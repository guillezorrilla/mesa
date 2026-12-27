// The Worker entrypoint: the only place that picks the real fetch and rate limiter (ADR-0008).

import { type Env, handle } from './broker.js';
import type { D1 } from './d1.js';
import { d1Installs } from './installs/d1.js';
import { unlimited } from './limit.js';
import { apnsPusher } from './pairing/apns.js';
import { Pairing as PairingObject, type PairingObjectState } from './pairing/pairing.js';
import { d1Shares } from './shares/d1.js';

/** Cloudflare's rate-limit binding: the ratelimits of wrangler.toml. */
type RateLimiter = { limit: (options: { key: string }) => Promise<{ success: boolean }> };

const limitOf = (limiter: RateLimiter | undefined) =>
  limiter ? async (key: string) => (await limiter.limit({ key })).success : unlimited;

export default {
  fetch: (request: Request, env: Env) => {
    // Bindings arrive on env beside the string secrets; without a rate limit (self-hosted) nothing
    // is limited, and without their D1 database the install and share routes answer not_configured.
    const bindings = env as unknown as {
      FEEDBACK_LIMIT?: RateLimiter;
      INSTALLS_LIMIT?: RateLimiter;
      DB?: D1;
      SHARES?: D1;
      SHARE_UPLOAD_LIMIT?: RateLimiter;
      SHARE_VIEW_LIMIT?: RateLimiter;
      PAIRING_LIMIT?: RateLimiter;
      PAIRINGS?: {
        idFromName: (name: string) => unknown;
        get: (id: unknown) => { fetch: (request: Request) => Promise<Response> };
      };
    };
    const pairings = bindings.PAIRINGS;
    return handle(request, env, (url, init) => fetch(url, init), {
      limit: limitOf(bindings.FEEDBACK_LIMIT),
      installs: bindings.DB && {
        store: d1Installs(bindings.DB),
        limit: limitOf(bindings.INSTALLS_LIMIT),
        now: () => new Date(),
      },
      pairings: pairings && {
        stub: (pairingId) => pairings.get(pairings.idFromName(pairingId)),
        limit: limitOf(bindings.PAIRING_LIMIT),
      },
      shares: bindings.SHARES && {
        store: d1Shares(bindings.SHARES),
        uploads: limitOf(bindings.SHARE_UPLOAD_LIMIT),
        views: limitOf(bindings.SHARE_VIEW_LIMIT),
        now: () => new Date(),
      },
    });
  },
  /** The daily cron: expired shares and past days' upload counts go. */
  scheduled: async (_event: unknown, env: Env) => {
    const db = (env as unknown as { SHARES?: D1 }).SHARES;
    if (db) await d1Shares(db).sweep(Date.now());
  },
};

/** One APNs sender per isolate, so every pairing's pushes share its provider token. */
const apns = apnsPusher(
  (url, init) => fetch(url, init),
  () => new Date(),
);

declare const WebSocketRequestResponsePair: new (request: string, response: string) => unknown;

/** The PAIRINGS Durable Object class (wrangler.toml), sending pushes through APNs. */
export class Pairing extends PairingObject {
  constructor(
    state: PairingObjectState & { setWebSocketAutoResponse(pair: unknown): void },
    env: Env,
  ) {
    super(state, env, () => new Date(), apns);
    state.setWebSocketAutoResponse(
      new WebSocketRequestResponsePair('{"t":"ping"}', '{"t":"pong"}'),
    );
  }
}
