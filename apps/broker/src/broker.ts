import { about } from './about.js';
import { feedback } from './feedback/feedback.js';
import { type InstallsDeps, installsRoute } from './installs/installs.js';
import { callerKey, type Limit, unlimited } from './limit.js';
import { TERMS } from './oauth/pages.js';
import { PROVIDERS, type Provider } from './oauth/providers.js';
import { type PairingsDeps, pairingsRoute } from './pairing/pairings.js';
import { json } from './respond.js';
import { shareLimits } from './shares/limits.js';
import { type SharesDeps, sharesRoute } from './shares/shares.js';
import { letViewerRead, SITE } from './site.js';

/** The Worker's secrets and variables. */
export type Env = Record<string, string | undefined>;
/** How the broker reaches a vendor: the Worker's fetch, or a fake in tests. */
export type Upstream = (url: string, init: RequestInit) => Promise<Response>;

/** The loopback port a callback's `state` (`<nonce>.<port>`) names, or undefined when it names none. */
function loopbackPort(state: string | null) {
  const port = state?.split('.').at(-1);
  if (!state?.includes('.') || !port || !/^\d+$/.test(port)) return undefined;
  const n = Number(port);
  return n >= 1024 && n <= 65535 ? n : undefined;
}

/** The token request's body, or undefined when it is not one of the two grants. */
function grant(body: unknown): Record<string, string> | undefined {
  if (typeof body !== 'object' || body === null) return undefined;
  const { grant_type, code, refresh_token } = body as Record<string, unknown>;
  if (grant_type === 'authorization_code' && typeof code === 'string' && code)
    return { grant_type, code };
  if (grant_type === 'refresh_token' && typeof refresh_token === 'string' && refresh_token)
    return { grant_type, refresh_token };
  return undefined;
}

/**
 * The broker (ADR-0014): sends the browser to a vendor's sign-in, relays the vendor's answer to
 * Mesa's loopback listener, and exchanges or refreshes tokens with the client secret only it holds.
 * It never logs a request or response body. It also serves the terms, sends to the site's privacy policy, opens
 * an issue from a person's feedback (ADR-0025), `limit` deciding whether a caller may send more,
 * counts anonymous installs (ADR-0026), routes each Pairing's requests to its Durable Object, and
 * keeps sealed shares (ADR-0041). One whose own limits do not read does nothing but say so.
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
  const [, route, source = '', extra] = url.pathname.split('/');
  if (extra !== undefined || !['authorize', 'callback', 'token'].includes(route ?? ''))
    return json(404, { error: 'not_found' });
  const provider: Provider | undefined = Object.hasOwn(PROVIDERS, source)
    ? PROVIDERS[source]
    : undefined;
  if (!provider) return json(404, { error: 'unknown_source' });
  // Not by the address the app asked at: a vendor may know only one of the broker's (docs/broker.md).
  const redirectUri = env[provider.env.callback] || `${url.origin}/callback/${source}`;

  if (route === 'callback' && request.method === 'GET') {
    const port = loopbackPort(url.searchParams.get('state'));
    if (!port) return json(400, { error: 'bad_state' });
    return Response.redirect(`http://127.0.0.1:${port}/callback${url.search}`, 302);
  }

  const clientId = env[provider.env.clientId];
  const clientSecret = env[provider.env.clientSecret];
  if (!clientId || !clientSecret) return json(500, { error: 'not_configured' });

  if (route === 'authorize' && request.method === 'GET') {
    const state = url.searchParams.get('state');
    if (!state) return json(400, { error: 'missing_state' });
    const to = new URL(provider.authorizeUrl);
    to.search = new URLSearchParams({
      client_id: clientId,
      ...(provider.scopes ? { scope: provider.scopes } : {}),
      redirect_uri: redirectUri,
      state,
      ...provider.params,
    }).toString();
    return Response.redirect(to.toString(), 302);
  }

  if (route === 'token' && request.method === 'POST') {
    const body = grant(await request.json().catch(() => undefined));
    if (!body) return json(400, { error: 'bad_request' });
    const basic = provider.clientAuth === 'basic';
    const form = provider.tokenBody === 'form';
    const fields: Record<string, string> = {
      ...body,
      ...(basic ? {} : { client_id: clientId, client_secret: clientSecret }),
      ...(body.grant_type === 'authorization_code' ? { redirect_uri: redirectUri } : {}),
    };
    const answer = await upstream(provider.tokenUrl, {
      method: 'POST',
      headers: {
        'content-type': form ? 'application/x-www-form-urlencoded' : 'application/json',
        accept: 'application/json',
        ...(basic ? { authorization: `Basic ${btoa(`${clientId}:${clientSecret}`)}` } : {}),
      },
      body: form ? new URLSearchParams(fields).toString() : JSON.stringify(fields),
    });
    return new Response(await answer.text(), {
      status: answer.status,
      headers: { 'content-type': 'application/json', 'cache-control': 'no-store' },
    });
  }
  return json(404, { error: 'not_found' });
}
