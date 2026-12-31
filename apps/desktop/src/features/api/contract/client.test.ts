// Runs the client and command line Mesa writes from a contract, on a loopback server.
import { execFile } from 'node:child_process';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, expect, test } from 'vitest';

const written = '../../../../../../rust/mesa-core/src/api/contract/';
const rows = {
  getShip: {
    method: 'GET',
    url: '/ships/{shipId}',
    required: ['path.shipId', 'query.tide'],
    path: ['shipId'],
    query: ['tide', 'tag'],
    headers: [],
  },
  addTide: {
    method: 'POST',
    url: '/tides',
    required: ['headers.X-Dock', 'body'],
    path: [],
    query: [],
    headers: ['X-Dock'],
    type: 'application/x-www-form-urlencoded',
  },
  readChart: {
    method: 'GET',
    url: '/charts/{chart+}',
    required: ['path.chart'],
    path: ['chart'],
    query: [],
    headers: [],
  },
  addShip: { method: 'POST', url: '/ships', required: ['body'], path: [], query: [], headers: [] },
};
let folder: string;
let base: string;
const server = createServer(async (request, response) => {
  let body = '';
  for await (const part of request) body += part;
  const { method, url, headers } = request;
  response.writeHead(url === '/ships' && !headers.authorization ? 401 : 200, {
    'Content-Type': 'application/json',
  });
  response.end(JSON.stringify({ method, url, type: headers['content-type'], body }));
});
const run = (args: string[], env = {}) =>
  new Promise<{ code: number; out: string; err: string }>((done) => {
    const child = execFile(
      process.execPath,
      [join(folder, 'api.mjs'), ...args],
      { env: { API_BASE_URL: base, ...env } },
      (_, out, err) => done({ code: child.exitCode ?? -1, out, err }),
    );
  });

beforeAll(async () => {
  folder = await mkdtemp(join(tmpdir(), 'mesa-client-'));
  const read = (name: string) => readFile(new URL(written + name, import.meta.url), 'utf8');
  const client = (await read('client.mjs')).replace('{/* operations */}', JSON.stringify(rows));
  await writeFile(join(folder, 'client.mjs'), client);
  await writeFile(join(folder, 'api.mjs'), client + (await read('cli.mjs')));
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});
afterAll(async () => {
  server.close();
  await rm(folder, { recursive: true });
});

test('the generated client calls each operation and refuses incomplete input', async () => {
  const { createClient, ApiError } = await import(join(folder, 'client.mjs'));
  const api = createClient({ baseUrl: `${base}/` });
  const { status, data } = await api.getShip({
    path: { shipId: 'a/b c' },
    query: { tide: 'high', tag: ['x', 'y'] },
  });
  expect([status, data.url]).toEqual([200, '/ships/a%2Fb%20c?tide=high&tag=x&tag=y']);
  await expect(api.getShip({ path: { shipId: '..' }, query: { tide: 1 } })).rejects.toThrow('path');
  const chart = await api.readChart({ path: { chart: 'north/bay 7' } });
  expect(chart.data.url).toBe('/charts/north/bay%207');
  await expect(api.readChart({ path: { chart: 'north/../7' } })).rejects.toThrow('cannot use');
  await expect(api.getShip({ path: { shipId: 1 } })).rejects.toThrow('getShip needs query.tide');
  const docked = createClient({ baseUrl: base, headers: { 'x-dock': '4' } });
  const form = await docked.addTide({ body: { level: 'very high' } });
  expect(form.data).toMatchObject({
    type: 'application/x-www-form-urlencoded',
    body: 'level=very+high',
  });
  await expect(api.addTide({ body: 'level=1' })).rejects.toThrow('needs headers.X-Dock');
  const refused = await api.addShip({ body: { name: 'Kelp' } }).catch((error: unknown) => error);
  expect(refused).toBeInstanceOf(ApiError);
  expect(refused).toMatchObject({ status: 401, body: { type: 'application/json' } });
});

test('the generated command line sends, reports a failure and explains bad usage', async () => {
  const sent = await run(['addShip', '--body', '{"name":"Kelp"}'], {
    API_AUTHORIZATION: 'Bearer x',
  });
  expect([sent.code, JSON.parse(sent.out).body]).toEqual([0, '{"name":"Kelp"}']);
  expect((await run(['addShip', '--body', '{}'])).err).toContain('addShip answered HTTP 401');
  expect((await run(['addShip', '--body', '{}'])).code).toBe(1);
  const incomplete = await run(['getShip', '--path.shipId', '7']);
  expect([incomplete.code, incomplete.err]).toEqual([2, 'getShip needs query.tide\n']);
  expect((await run(['list'])).out).toContain('getShip  GET /ships/{shipId}  --path.shipId');
});
