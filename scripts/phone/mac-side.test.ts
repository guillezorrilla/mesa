import { execFileSync } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { globalAgent } from 'node:https';
import { join } from 'node:path';
import { Duplex, PassThrough, Readable } from 'node:stream';
import { setImmediate } from 'node:timers/promises';
import { tempDir, testEnv } from '@mesa/core/testing';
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

test('seed keeps both transcripts in the home the Phone listener gets from launchd', () => {
  const home = tempDir();
  const dir = tempDir();
  const inherited = join(home, 'other-claude');
  // Stand in for Mesa without starting tmux or running the window commands.
  writeFileSync(
    join(home, 'mesa'),
    `#!/bin/sh
set -eu
test "$CLAUDE_CONFIG_DIR" = "$HOME/.claude"
sessions="$HOME/.mesa/$MESA_PROFILE/sessions"
case "$1" in
  init) mkdir -p "$sessions" ;;
  register) test -d "$sessions" ;;
  open)
    case "$5" in *short) id=short001 ;; *long) id=long0001 ;; *) exit 1 ;; esac
    echo '{}' > "$sessions/$id.json"
    printf '{"data":{"id":"%s"}}' "$id"
    exit 0 ;;
  *) exit 1 ;;
esac
echo '{"data":{}}'
`,
    { mode: 0o700 },
  );
  const script = join(import.meta.dirname, 'mac-side.mjs');
  const output = execFileSync(process.execPath, [script, 'seed'], {
    encoding: 'utf8',
    env: {
      ...testEnv,
      PATH: `${home}:${testEnv.PATH}`,
      HOME: home,
      CLAUDE_CONFIG_DIR: inherited,
      MESA_PROFILE: 'measure',
      MEASURE_DIR: dir,
    },
  });
  const listenerHome = join(dir, 'home');
  expect(existsSync(join(home, '.claude'))).toBe(false);
  expect(existsSync(inherited)).toBe(false);
  expect(output).toContain('HOME="$MEASURE_DIR/home"');
  const seed = JSON.parse(readFileSync(join(dir, 'seed.json'), 'utf8'));
  const projects = join(listenerHome, '.claude', 'projects');
  const [folder] = readdirSync(projects);
  for (const { id, agentSessionId, log } of [seed.short, seed.long]) {
    const record = join(listenerHome, '.mesa', 'measure', 'sessions', `${id}.json`);
    expect(JSON.parse(readFileSync(record, 'utf8')).agentSessionId).toBe(agentSessionId);
    expect(log).toBe(join(projects, folder, `${agentSessionId}.jsonl`));
  }
  expect(statSync(seed.short.log).size).toBeGreaterThan(0);
  expect(statSync(seed.long.log).size).toBeGreaterThanOrEqual(7e6);
});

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
