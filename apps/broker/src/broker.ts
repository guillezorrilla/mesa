import { about } from './about.js';
import { feedback } from './feedback/feedback.js';
import { type InstallsDeps, installsRoute } from './installs/installs.js';
import { callerKey, type Limit, unlimited } from './limit.js';
import { oauthRoute } from './oauth/oauth.js';
import { TERMS } from './oauth/pages.js';
import { type PairingsDeps, pairingsRoute } from './pairing/pairings.js';
import { json } from './respond.js';
import { shareLimits } from './shares/limits.js';
import { type SharesDeps, sharesRoute } from './shares/shares.js';
import { letViewerRead, SITE } from './site.js';

/** The Worker's secrets and variables. */
export type Env = Record<string, string | undefined>;
/** How the broker reaches a vendor: the Worker's fetch, or a fake in tests. */
export type Upstream = (url: string, init: RequestInit) => Promise<Response>;

/**
 * The broker (ADR-0014): picks which part answers a request, and never logs a
 * request or response body. A vendor's sign-in is oauth/oauth.ts. It also serves the terms, sends
 * to the site's privacy policy, opens an issue from a person's feedback (ADR-0025), `limit`
 * deciding whether a caller may send more, counts anonymous installs (ADR-0026), routes each
 * Pairing's requests to its Durable Object, and keeps sealed shares (ADR-0041). One whose own
 * limits do not read does nothing but say so.
 */
export async function handle(
  request: Request,
  env: Env,
  upstream: Upstream,
  {
    limit = unlimited,
    installs,
    pairings,
    shares,
  }: { limit?: Limit; installs?: InstallsDeps; pairings?: PairingsDeps; shares?: SharesDeps } = {},
): Promise<Response> {
  const url = new URL(request.url);
  const limits = shareLimits(env);
  if (typeof limits === 'string') return json(500, { error: 'bad_limits', reason: limits });
  if (url.pathname === '/about' && request.method === 'GET')
    return json(200, about(env, { shares: !!shares, pairings: !!pairings }, limits));
  if (url.pathname === '/pairings' || url.pathname.startsWith('/pairings/'))
    return pairingsRoute(request, url.pathname, pairings);
  if (url.pathname === '/shares' || url.pathname.startsWith('/shares/'))
    return sharesRoute(request, url.pathname, env, shares, limits);
  if (url.pathname === '/installs' || url.pathname.startsWith('/installs/')) {
    const [status, body] = await installsRoute(request, url.pathname, installs);
    return json(status, body);
  }
  if (url.pathname === '/feedback' && request.method === 'POST') {
    const answer = (await limit(callerKey(request)))
      ? json(...(await feedback(await request.json().catch(() => undefined), env, upstream)))
      : json(429, { error: 'rate_limited' });
    // The share page's Report this page reads whether its report arrived.
    letViewerRead(answer, request, env);
    return answer;
  }
  // The vendors' app listings link to both.
  if (request.method === 'GET' && url.pathname === '/privacy')
    return Response.redirect(`${SITE}/privacy`, 302);
  if (request.method === 'GET' && url.pathname === '/terms')
    return new Response(TERMS, { headers: { 'content-type': 'text/html; charset=utf-8' } });
  return oauthRoute(request, url, env, upstream);
}
