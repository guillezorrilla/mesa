import type { Http } from '../lib/http.js';

/** One request fakeHttp saw, its header names lowercase. */
export type FakeRequest = {
  method: string;
  url: string;
  headers: Record<string, string>;
  body?: string;
};
type FakeAnswer = { status?: number; headers?: Record<string, string> } & (
  | { body: unknown }
  | { html: string }
  | { bytes: Uint8Array<ArrayBuffer> }
);

/**
 * HTTP answered from `routes` by `<METHOD> <url>`, a JSON body each (or an HTML page or bytes), or a
 * function of the request; any other request is a 404. Every request is recorded, and `routes` may
 * change mid-test.
 */
export function fakeHttp(
  routes: Record<string, FakeAnswer | ((request: FakeRequest) => FakeAnswer)> = {},
) {
  const requests: FakeRequest[] = [];
  const http: Http = async (url, init) => {
    const request: FakeRequest = {
      method: init?.method ?? 'GET',
      url,
      headers: Object.fromEntries(new Headers(init?.headers)),
      ...(init?.body === undefined ? {} : { body: String(init.body) }),
    };
    requests.push(request);
    const route = routes[`${request.method} ${url}`];
    const answer = typeof route === 'function' ? route(request) : route;
    const status = answer ? (answer.status ?? 200) : 404;
    const headers = answer?.headers ?? {};
    if (answer && 'bytes' in answer) return new Response(answer.bytes, { status, headers });
    if (answer && 'html' in answer) {
      return new Response(answer.html, {
        status,
        headers: { 'content-type': 'text/html', ...headers },
      });
    }
    return new Response(JSON.stringify(answer ? answer.body : { error: 'not_found' }), {
      status,
      headers: { 'content-type': 'application/json', ...headers },
    });
  };
  return { http, requests, routes };
}
