import { expect, test, vi } from 'vitest';
import { directPath } from './direct-path.js';
import { openMessage, type PhoneMessage, sealMessage } from './envelope.js';
import { phoneLine } from './line.js';
import { mailbox, type SocketEvents } from './mailbox.js';
import { newKeyPair, sideKeys } from './seal.js';
import { REORDER_US, takenSeqs } from './taken.js';

const pairingId = 'pairing-0123456789abcdef';
const mac = newKeyPair();
const phone = newKeyPair();
const macKeys = sideKeys({
  side: 'mac',
  privateKey: mac.privateKey,
  peerPublicKey: phone.publicKey,
  pairingId,
});
const phoneKeys = sideKeys({
  side: 'phone',
  privateKey: phone.privateKey,
  peerPublicKey: mac.publicKey,
  pairingId,
});
const at = new Date('2026-11-12T12:00:00Z');
const fromPhone = (seq: number, message: PhoneMessage) => sealMessage(phoneKeys, seq, at, message);

/** The Mac's mailbox, its relay socket's events for the test to drive, and what it took. */
function macMailbox() {
  let relay: SocketEvents | undefined;
  const sent: string[] = [];
  const got: PhoneMessage[] = [];
  const box = mailbox(
    {
      connect: (_url, on) => {
        relay = on;
        return { send: (data) => sent.push(data), close: () => {} };
      },
      now: () => at,
    },
    {
      broker: 'https://broker.test',
      pairingId,
      token: 'mac',
      keys: macKeys,
      sentSeq: 0,
      takenSeq: 0,
    },
    { message: (message) => got.push(message) },
  );
  box.connect();
  const frame = (fields: object) => relay?.message(JSON.stringify(fields));
  frame({ t: 'ready' });
  return { box, frame, sent, got };
}

/** A socket the phone (or a stranger) opened to the Mac's own. */
const peerSocket = () => {
  const sent: string[] = [];
  let closed = false;
  const socket = {
    send: (data: string) => sent.push(data),
    close: () => {
      closed = true;
    },
  };
  return { socket, sent, closed: () => closed };
};

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
const oldUrl = 'ws://192.168.1.5:7000/';
const currentUrl = 'ws://100.64.0.2:8000/';
const offer: PhoneMessage = { kind: 'direct', hosts: ['100.64.0.2'], port: 8000 };

test('a remembered dial asks in parallel, rejects a stranger and keeps the verified replacement', async ({
  onTestFinished,
}) => {
  vi.useFakeTimers({ now: at });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const sockets: (ReturnType<typeof peerSocket> & { url: string; on: SocketEvents })[] = [];
  const remembered: (string | undefined)[] = [];
  const line = phoneLine(
    {
      connect: (url, on) => {
        const peer = peerSocket();
        sockets.push({ ...peer, url, on });
        return peer.socket;
      },
      now: () => new Date(),
      wait,
      newId: () => 'first',
    },
    {
      broker: 'https://broker.test',
      pairingId,
      token: 'phone',
      keys: phoneKeys,
      sentSeq: 0,
      takenSeq: 0,
      directUrl: oldUrl,
    },
    { remember: (url) => remembered.push(url) },
  );
  const next = () => {
    const socket = sockets.shift();
    if (!socket) throw new Error('expected a dial');
    socket.on.open();
    return socket;
  };
  line.connect();
  const relay = next();
  const stranger = next();
  expect(stranger.url).toBe(oldUrl);
  relay.on.message(JSON.stringify({ t: 'ready' }));
  const ask = relay.sent.map((data) => JSON.parse(data)).find((frame) => frame.t === 'send');
  expect(openMessage(macKeys, ask.box, 0)).toMatchObject({ message: { kind: 'direct' } });
  relay.on.message(JSON.stringify({ t: 'msg', id: 1, box: sealMessage(macKeys, 1, at, offer) }));
  stranger.on.message(JSON.stringify({ t: 'ready' }));
  expect(stranger.closed()).toBe(true);
  expect(line.path()).toBe('relay');
  await vi.advanceTimersByTimeAsync(1000);
  expect(remembered).toEqual([undefined]);

  const mac = macMailbox();
  const current = next();
  expect(current.url).toBe(currentUrl);
  const accept = (peer: typeof current) => {
    const direct = mac.box.accept({ send: peer.on.message, close: peer.on.close });
    direct.message(peer.sent[0] ?? '');
    return direct;
  };
  accept(current);
  expect(remembered).toEqual([undefined, currentUrl]);
  line.nudge();
  expect(current.closed()).toBe(true);
  expect(relay.closed()).toBe(true);
  expect(next().url).toBe(relay.url);
  expect(next().url).toBe(currentUrl);
  line.close();
  line.nudge();
  expect(sockets).toHaveLength(0);
  line.connect();
  next().on.message(JSON.stringify({ t: 'ready' }));
  const kept = next();
  expect(kept.url).toBe(currentUrl);
  const first = line.call({ method: 'sessions' });
  const direct = accept(kept);
  expect(line.path()).toBe('tailscale');
  direct.message(kept.sent[1] ?? '');
  expect(mac.got.at(-1)).toMatchObject({ kind: 'request', id: 'first' });
  mac.box.send({ kind: 'response', id: 'first', result: { rows: [] } });
  await expect(first).resolves.toEqual({ rows: [] });
  line.close();
});

test('relay probes run every 15 seconds for a minute then every minute and support older Macs', async ({
  onTestFinished,
}) => {
  vi.useFakeTimers({ now: at });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const asked: number[] = [];
  const remember = vi.fn();
  const dial = vi.fn();
  const paths = directPath(
    { now: Date.now, wait },
    {
      askDirect: () => asked.push(Date.now() - at.getTime()),
      dial,
      undial: () => {},
      release: () => {},
    },
    { path: () => {}, remember },
  );
  paths.start();
  await vi.advanceTimersByTimeAsync(120_000);
  expect(asked).toEqual([0, 15_000, 30_000, 45_000, 60_000, 120_000]);
  paths.heard(offer);
  expect(dial).toHaveBeenCalledWith([currentUrl], false);
  paths.moved(currentUrl, false);
  expect(paths.path()).toBe('tailscale');
  expect(remember).not.toHaveBeenCalled();
  paths.moved(undefined);
  await vi.advanceTimersByTimeAsync(15_000);
  expect(asked.at(-1)).toBe(135_000);
  paths.stop();
  paths.nudge();
  await vi.advanceTimersByTimeAsync(60_000);
  expect(asked.at(-1)).toBe(135_000);
});

test('a slow first dial holds sends for 450 ms and goes on until its second is up', async ({
  onTestFinished,
}) => {
  vi.useFakeTimers({ now: at });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const box = { askDirect: vi.fn(), dial: vi.fn(), undial: vi.fn(), release: vi.fn() };
  const paths = directPath({ now: Date.now, wait }, box, { path: () => {} }, oldUrl);
  paths.start();
  expect(box.dial).toHaveBeenCalledWith([oldUrl], true, true);
  await vi.advanceTimersByTimeAsync(450);
  expect(box.release).toHaveBeenCalledOnce();
  expect(box.undial).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(550);
  expect(box.undial).toHaveBeenCalledOnce();
  paths.stop();
});

test('a box both paths deliver is taken once, and one the relay delivers late is still taken', () => {
  const { box, frame, got } = macMailbox();
  const peer = peerSocket();
  const direct = box.accept(peer.socket);
  direct.message(JSON.stringify({ t: 'auth', box: fromPhone(100, { kind: 'direct' }) }));
  expect(peer.sent).toEqual([JSON.stringify({ t: 'ready' })]);

  const both = fromPhone(300, { kind: 'text', text: 'over both paths' });
  direct.message(JSON.stringify({ t: 'send', box: both }));
  frame({ t: 'msg', id: 1, box: both });
  frame({ t: 'msg', id: 2, box: fromPhone(200, { kind: 'text', text: 'late by the relay' }) });
  expect(got).toEqual([
    { kind: 'direct' },
    { kind: 'text', text: 'over both paths' },
    { kind: 'text', text: 'late by the relay' },
  ]);
});

test('the Mac answers on the path the phone last spoke on', () => {
  const { box, frame, sent } = macMailbox();
  const peer = peerSocket();
  box
    .accept(peer.socket)
    .message(JSON.stringify({ t: 'auth', box: fromPhone(100, { kind: 'direct' }) }));
  box.send({ kind: 'text', text: 'direct' });
  expect(peer.sent.map((data) => JSON.parse(data).t)).toEqual(['ready', 'msg']);

  frame({ t: 'msg', id: 1, box: fromPhone(200, { kind: 'direct' }) });
  box.send({ kind: 'text', text: 'relay' });
  expect(peer.sent).toHaveLength(2);
  expect(sent.map((data) => JSON.parse(data).t)).toEqual(['ack', 'send']);
});

test('a stranger on the network, or a replayed hello, gets the socket closed and nothing else', () => {
  const { box } = macMailbox();
  const hello = fromPhone(100, { kind: 'direct' });
  const phoneSide = peerSocket();
  box.accept(phoneSide.socket).message(JSON.stringify({ t: 'auth', box: hello }));

  for (const frame of [
    { t: 'auth', box: hello },
    { t: 'auth', token: 'phone-token' },
    { t: 'send', box: fromPhone(200, { kind: 'text', text: 'no hello first' }) },
    { t: 'auth', box: sealMessage(macKeys, 300, at, { kind: 'direct' }) },
  ]) {
    const stranger = peerSocket();
    box.accept(stranger.socket).message(JSON.stringify(frame));
    expect(stranger.closed()).toBe(true);
    expect(stranger.sent).toEqual([]);
  }
});

test('seqs are taken once, out of order within REORDER_US, and never under the last kept', () => {
  const seqs = takenSeqs(1000);
  expect(seqs.take(1000)).toBe(false);
  expect(seqs.take(5000)).toBe(true);
  expect(seqs.take(3000)).toBe(true);
  expect(seqs.take(3000)).toBe(false);
  expect(seqs.last()).toBe(5000);
  expect(seqs.take(5000 + REORDER_US + 1)).toBe(true);
  expect(seqs.floor()).toBe(5001);
  expect(seqs.take(5001)).toBe(false);
  expect(seqs.take(5002)).toBe(true);
});
