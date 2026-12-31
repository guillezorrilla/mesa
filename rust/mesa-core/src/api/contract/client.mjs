// JavaScript client written by Mesa from the reviewed contract. It needs no package and runs in
// Node 18 or newer and in browsers. Regenerate it instead of editing it.

export const operations = {/* operations */};

export class ApiError extends Error {
  constructor(operation, status, body) {
    super(`${operation} answered HTTP ${status}`);
    this.name = 'ApiError';
    this.operation = operation;
    this.status = status;
    this.body = body;
  }
}

const given = (value) => value !== undefined && value !== null;

function target(baseUrl, name, input, headers) {
  const operation = operations[name];
  for (const field of operation.required) {
    const [place, ...rest] = field.split('.');
    const key = rest.join('.');
    // A header can come from the client's own, in any case.
    const value =
      place === 'body' ? input.body : place === 'headers' ? headers.get(key) : input[place]?.[key];
    if (!given(value) || (place === 'path' && value === '')) {
      throw new TypeError(`${name} needs ${field}`);
    }
  }
  for (const place of ['path', 'query', 'headers']) {
    for (const key of Object.keys(input[place] ?? {})) {
      // A header the contract does not list, such as a sign-in, is still sent.
      if (place !== 'headers' && !operation[place].includes(key)) {
        throw new TypeError(`${name} has no ${place}.${key}`);
      }
    }
  }
  const path = operation.url.replace(/\{([^{}+]+)(\+?)\}/g, (_, key, greedy) => {
    const value = String(input.path[key]);
    // A greedy one takes several segments. Dots alone would climb to another path.
    const parts = greedy ? value.split('/') : [value];
    if (parts.some((part) => /^\.{1,2}$/.test(part))) {
      throw new TypeError(`${name} cannot use path.${key} "${value}"`);
    }
    return parts.map(encodeURIComponent).join('/');
  });
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(input.query ?? {})) {
    for (const item of [value].flat()) if (given(item)) query.append(key, String(item));
  }
  const text = query.toString();
  return String(baseUrl).replace(/\/+$/, '') + path + (text && `?${text}`);
}

/** The body as it is sent. An object is written as the contract's JSON or form. */
function encoded(name, body, type) {
  if (typeof body === 'string') return body;
  if (/[/+]json\b/.test(type)) return JSON.stringify(body);
  if (type === 'application/x-www-form-urlencoded') return new URLSearchParams(body).toString();
  if (body instanceof FormData || body instanceof Blob || ArrayBuffer.isView(body)) return body;
  throw new TypeError(`${name} takes ${type}. Give the body as text, a Blob or FormData`);
}

/**
 * One method for each operation. Each takes `{ path, query, headers, body, signal }` and gives
 * `{ status, headers, data }`, or throws an ApiError when the status is not a success.
 */
export function createClient({ baseUrl, headers = {}, fetch = globalThis.fetch }) {
  if (!/^https?:\/\//.test(baseUrl ?? '')) throw new TypeError('Give baseUrl as an HTTP URL');
  const call = async (name, input = {}) => {
    const { method, type = 'application/json' } = operations[name];
    const all = new Headers(headers);
    for (const [key, value] of Object.entries(input.headers ?? {})) all.set(key, String(value));
    const options = { method, headers: all, redirect: 'manual', signal: input.signal };
    if (given(input.body)) {
      options.body = encoded(name, input.body, type);
      // FormData names its own type, with the boundary.
      const own = options.body instanceof FormData;
      if (!own && !all.has('content-type')) all.set('Content-Type', type);
    }
    const response = await fetch(target(baseUrl, name, input, all), options);
    const text = await response.text();
    let data = text;
    if (/[/+]json\b/.test(response.headers.get('content-type') ?? '') && text) {
      data = JSON.parse(text);
    }
    if (!response.ok) throw new ApiError(name, response.status, data);
    return { status: response.status, headers: response.headers, data };
  };
  return Object.fromEntries(
    Object.keys(operations).map((name) => [name, (input) => call(name, input)]),
  );
}
