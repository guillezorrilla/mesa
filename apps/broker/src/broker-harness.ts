// The broker tests' set-up: a fake vendor, D1 over SQLite, and a broker that keeps shares.
import { vi } from 'vitest';
import { type Env, handle, type Upstream } from './broker.js';
import type { D1 } from './installs/d1.js';
import type { Limit } from './limit.js';
import { d1Shares } from './shares/d1.js';
import type { SharesDeps } from './shares/shares.js';

export const ENV: Env = {
  ATLASSIAN_CLIENT_ID: 'client-1',
  ATLASSIAN_CLIENT_SECRET: 'secret-1',
  NOTION_CLIENT_ID: 'notion-client',
  NOTION_CLIENT_SECRET: 'notion-secret',
  CLICKUP_CLIENT_ID: 'clickup-client',
  CLICKUP_CLIENT_SECRET: 'clickup-secret',
  LINEAR_CLIENT_ID: 'linear-client',
  LINEAR_CLIENT_SECRET: 'linear-secret',
  GITHUB_CLIENT_ID: 'github-client',
  GITHUB_CLIENT_SECRET: 'github-secret',
};
export const BROKER = 'https://broker.example.test';

/**
 * A vendor token endpoint that records each request (its body read as JSON, or as a form when sent
 * as one) and answers `status` with `body`.
 */
export function vendor(
  status = 200,
  body: unknown = { access_token: 'at-1', refresh_token: 'rt-1' },
) {
  const calls: { url: string; body: unknown; authorization?: string | null; form?: true }[] = [];
  const upstream: Upstream = async (url, init) => {
    const headers = new Headers(init.headers);
    const authorization = headers.get('authorization');
    const form = headers.get('content-type') === 'application/x-www-form-urlencoded';
    calls.push({
      url,
      body: form
        ? Object.fromEntries(new URLSearchParams(String(init.body)))
        : JSON.parse(String(init.body)),
      ...(authorization ? { authorization } : {}),
      ...(form ? { form } : {}),
    });
    return new Response(JSON.stringify(body), { status });
  };
  return { upstream, calls };
}

export const get = (path: string, env = ENV) =>
  handle(new Request(`${BROKER}${path}`), env, vendor().upstream);
export const post = (path: string, body: unknown, upstream: Upstream, env = ENV) =>
  handle(
    new Request(`${BROKER}${path}`, { method: 'POST', body: JSON.stringify(body) }),
    env,
    upstream,
  );

/** Every console method silenced and watched; the test file restores them after each test. */
export const consoleSpies = () =>
  (['log', 'info', 'warn', 'error', 'debug'] as const).map((name) =>
    vi.spyOn(console, name).mockImplementation(() => {}),
  );

/**
 * A D1 over Node's SQLite with one of the broker's migrations applied, so the store's own SQL runs.
 * Imported by name so the Worker's types need no Node ones.
 */
export async function sqliteD1(file = '../migrations/0001_installs.sql') {
  const [sqlite, fs] = ['node:sqlite', 'node:fs'];
  const { DatabaseSync } = await import(sqlite);
  const { readFileSync } = await import(fs);
  const db = new DatabaseSync(':memory:');
  db.exec(readFileSync(new URL(file, import.meta.url), 'utf8'));
  type Bound = { sql: string; values: unknown[] };
  const d1: D1 = {
    prepare: (sql) => ({ bind: (...values: unknown[]): Bound => ({ sql, values }) }),
    batch: async (statements) =>
      (statements as Bound[]).map(({ sql, values }) => ({
        results: db.prepare(sql).all(...values),
      })),
  };
  const rows = (table: string): Record<string, unknown>[] =>
    db.prepare(`SELECT * FROM ${table} ORDER BY id, version`).all();
  return { d1, rows, db };
}

// Node 24 has no Uint8Array base64 yet; the Worker's runtime does (checked with wrangler dev).
const { Buffer: NodeBuffer } = await import(['node', 'buffer'].join(':'));
Uint8Array.prototype.toBase64 ??= function (this: Uint8Array) {
  return NodeBuffer.from(this).toString('base64url');
};
Uint8Array.fromBase64 ??= (text: string) => new Uint8Array(NodeBuffer.from(text, 'base64url'));

const SHARING_ENV: Env = { SHARES_ADDRESS_KEY: 'address-key', SHARES_ADMIN_TOKEN: 'admin-1' };
export const sealed = (size = 40, fill = 7) => new Uint8Array(size).fill(fill);

/** A broker over a share store in memory and a clock the test moves; `over` replaces its parts. */
export async function sharesBroker(env: Env = {}, over: Partial<SharesDeps> = {}) {
  const { d1, db } = await sqliteD1('../migrations-shares/0001_shares.sql');
  const clock = { now: new Date('2026-12-21T10:00:00.000Z') };
  const store = d1Shares(d1);
  const allowed: Limit = async () => true;
  const shares = { store, uploads: allowed, views: allowed, now: () => clock.now, ...over };
  const send = (
    method: string,
    path: string,
    {
      body,
      token,
      ip = '203.0.113.7',
      origin,
      env: also,
    }: { body?: BodyInit; token?: string; ip?: string; origin?: string; env?: Env } = {},
  ) =>
    handle(
      new Request(`${BROKER}${path}`, {
        method,
        ...(body === undefined ? {} : { body }),
        headers: {
          'cf-connecting-ip': ip,
          ...(token ? { authorization: `Bearer ${token}` } : {}),
          ...(origin ? { origin } : {}),
        },
        // Node takes a stream as the body only with it.
        duplex: 'half',
      } as RequestInit),
      { ...SHARING_ENV, ...env, ...also },
      vendor().upstream,
      { shares },
    );
  const create = async (body: BodyInit = sealed(), path = '/shares', ip?: string) => {
    const answer = await send('POST', path, { body, ip });
    return { status: answer.status, answer, ...((await answer.clone().json()) as Kept) };
  };
  const held = () => db.prepare('SELECT chars FROM shares_held').get().chars as number;
  return { send, create, store, db, clock, held };
}
type Kept = {
  id: string;
  ownerToken: string;
  expiresAt: string;
  error?: string;
  scope?: string;
  resetsAt?: string;
};
