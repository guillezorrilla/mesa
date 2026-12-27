import { once } from 'node:events';
import { globalAgent } from 'node:https';
import { Duplex, PassThrough, Readable } from 'node:stream';
import { setImmediate } from 'node:timers/promises';
import { afterEach, expect, test, vi } from 'vitest';
import { tapServer } from './mac-side.mjs';

const broker = 'https://broker.example.test:8443';
const pairing = '/pairings/abcde01234567-_xyz';
const headers = {
  host: 'other.invalid',
  'x-forwarded-host': 'other.invalid',
  authorization: 'Bearer invented',
  upgrade: 'websocket',
  'sec-websocket-key': 'invented',
  'sec-websocket-version': '13',
};

// Let Node serialize and parse HTTP, but replace the TLS connection before any DNS or socket use.
function socket() {
  const sent: Buffer[] = [];
  return Object.assign(
    new Duplex({
      read() {},
      write(chunk, _, done) {
        sent.push(chunk);
        done();
      },
    }),
    { setNoDelay() {}, text: () => Buffer.concat(sent).toString() },
  );
}

afterEach(() => vi.restoreAllMocks());

test('only pairing methods and timing probes reach the configured Broker, without redirects', async () => {
  const far = socket();
  const dial = vi.spyOn(globalAgent, 'createConnection').mockReturnValue(far);
  const note = vi.fn();
  for (const address of ['http://other.invalid', 'https://user@other.invalid', `${broker}/prefix`])
    expect(() => tapServer(address, note)).toThrow('MEASURE_BROKER');
  const tap = tapServer(broker, note);
  const call = (method: string, url: string) => {
    const request = Object.assign(Readable.from(['{}']), { method, url, headers });
    const response = Object.assign(new PassThrough(), { writeHead: vi.fn().mockReturnThis() });
    tap.emit('request', request, response);
    return response;
  };
  for (const url of [
    '//other.invalid/about',
    `${broker}/about`,
    '/\\other.invalid/about',
    '/a/../about',
    '/%2fabout',
    `${pairing}/%2e%2e/about`,
    '/about?',
    '/about#x',
    '/feedback',
    '/pairings/short',
    `${pairing}/socket`,
    `${pairing}/join`,
  ]) {
    expect(call('GET', url).writeHead).toHaveBeenCalledWith(400);
  }
  expect(call('DELETE', '/pairings').writeHead).toHaveBeenCalledWith(400);
  expect(dial).not.toHaveBeenCalled();
  const response = call('POST', `${pairing}/messages`);
  await setImmediate();
  expect(dial.mock.calls[0][0]).toMatchObject({ host: 'broker.example.test', port: 8443 });
  expect(far.text()).toContain(`POST ${pairing}/messages HTTP/1.1`);
  expect(far.text()).toContain('Host: broker.example.test:8443');
  expect(far.text()).toContain('authorization: Bearer invented');
  expect(far.text()).toContain('{}');
  expect(far.text()).not.toContain('other.invalid');
  far.push('HTTP/1.1 201 Created\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}');
  await once(response, 'finish');
  expect(response.read().toString()).toBe('{}');
  expect(note).toHaveBeenCalledWith({ kind: 'http', method: 'POST', status: 201 });

  const redirect = socket();
  dial.mockReturnValue(redirect);
  const probe = call('GET', '/about');
  redirect.push(
    'HTTP/1.1 302 Found\r\nLocation: https://other.invalid\r\nContent-Length: 0\r\nConnection: close\r\n\r\n',
  );
  await once(probe, 'finish');
  expect(probe.writeHead).toHaveBeenCalledWith(502);
  expect(dial).toHaveBeenCalledTimes(2);

  for (const [method, path] of [
    ['GET', '/cdn-cgi/trace'],
    ['POST', '/pairings'],
    ['GET', pairing],
    ['DELETE', pairing],
    ['GET', `${pairing}/messages`],
    ...['join', 'ack', 'device', 'push'].map((op) => ['POST', `${pairing}/${op}`]),
  ]) {
    const next = socket();
    dial.mockReturnValue(next);
    const result = call(method, path);
    await setImmediate();
    next.push('HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n');
    await once(result, 'finish');
    expect(next.text()).toContain(`${method} ${path} HTTP/1.1`);
  }
});

test('only the pairing socket upgrades, keeps both frame timings and refuses redirects', async () => {
  const far = socket();
  const dial = vi.spyOn(globalAgent, 'createConnection').mockReturnValue(far);
  const note = vi.fn();
  const tap = tapServer(broker, note);
  const upgrade = (url: string) => {
    const mac = socket();
    tap.emit('upgrade', { method: 'GET', url, headers }, mac, Buffer.alloc(0));
    return mac;
  };
  const path = `${pairing}/socket`;
  for (const url of [
    `//other.invalid${path}`,
    `/\\other.invalid${path}`,
    `${path}?x`,
    `${pairing}/messages`,
  ])
    expect(upgrade(url).destroyed).toBe(true);
  expect(dial).not.toHaveBeenCalled();

  const mac = upgrade(path);
  await setImmediate();
  expect(dial.mock.calls[0][0]).toMatchObject({ host: 'broker.example.test', port: 8443 });
  expect(far.text()).toContain(`GET ${path} HTTP/1.1`);
  expect(far.text()).toContain('Host: broker.example.test:8443');
  expect(far.text()).not.toContain('other.invalid');
  const data = '{"t":"msg","id":3,"box":"abc"}';
  const frame = Buffer.concat([Buffer.from([129, data.length]), Buffer.from(data)]);
  far.push(
    'HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: invented\r\n\r\n',
  );
  far.push(frame);
  mac.push(frame);
  await setImmediate();
  expect(mac.text()).toContain(data);
  expect(far.text()).toContain(data);
  for (const way of ['in', 'out'])
    expect(note).toHaveBeenCalledWith(
      expect.objectContaining({ kind: 'frame', way, id: 3, size: 3 }),
    );
  expect(JSON.stringify(note.mock.calls)).not.toContain('abc');
  mac.destroy();

  const redirect = socket();
  dial.mockReturnValue(redirect);
  const refused = upgrade(path);
  redirect.push('HTTP/1.1 307 Redirect\r\nLocation: https://other.invalid\r\n\r\n');
  await once(refused, 'close');
  expect(refused.text()).toBe('');
  expect(dial).toHaveBeenCalledTimes(2);
});
