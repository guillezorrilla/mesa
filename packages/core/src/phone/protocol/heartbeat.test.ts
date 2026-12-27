import { expect, test, vi } from 'vitest';
import { openMessage, sealMessage } from './envelope.js';
import { phoneLine } from './line.js';
import type { SocketEvents } from './mailbox.js';
import { newKeyPair, sideKeys } from './seal.js';

function setup() {
  const pairingId = 'tide';
  const mac = newKeyPair(),
    phone = newKeyPair();
  const keys = sideKeys({
    pairingId,
    side: 'phone',
    privateKey: phone.privateKey,
    peerPublicKey: mac.publicKey,
  });
  const other = sideKeys({
    pairingId,
    side: 'mac',
    privateKey: mac.privateKey,
    peerPublicKey: phone.publicKey,
  });
  const offline = vi.fn();
  const url = 'ws://192.168.1.2:1234/';
  const sockets: {
    url: string;
    on: SocketEvents;
    sent: string[];
    close: ReturnType<typeof vi.fn>;
  }[] = [];
  const line = phoneLine(
    {
      connect: (url, on) => {
        const sent: string[] = [];
        const close = vi.fn();
        sockets.push({ url, on, sent, close });
        return { send: (data) => sent.push(data), close };
      },
      now: () => new Date(),
      wait: (ms) => new Promise((done) => setTimeout(done, ms)),
      newId: () => 'call',
    },
    {
      pairingId,
      broker: 'https://broker.test',
      token: 'phone',
      keys,
      sentSeq: 0,
      takenSeq: 0,
      directUrl: url,
    },
    { offline },
  );
  line.connect();
  const [broker, direct] = sockets;
  if (!broker || !direct) throw new Error('both paths should dial immediately');
  broker.on.open();
  direct.on.open();
  const hello = openMessage(other, JSON.parse(direct.sent[0] ?? '').box, 0);
  if (typeof hello === 'string' || hello.message.kind !== 'direct' || !hello.message.proof)
    throw new Error('no challenge');
  const box = sealMessage(other, 1, new Date(), hello.message);
  direct.on.message(JSON.stringify({ t: 'ready', box, ping: true }));
  broker.on.message('{"t":"ready","ping":true}');
  return { line, sockets, broker, direct, offline, other };
}

test('a silent socket redials by ten seconds on both paths, and an older peer still answers', async () => {
  vi.useFakeTimers();
  try {
    const { line, sockets, broker, direct, other } = setup();
    expect(line.path()).toBe('lan');
    await vi.advanceTimersByTimeAsync(5000);
    for (const socket of [broker, direct]) {
      expect(socket.sent.at(-1)).toBe('{"t":"ping"}');
      socket.on.message('{"t":"pong"}');
    }
    await vi.advanceTimersByTimeAsync(9999);
    expect(sockets).toHaveLength(2);
    await vi.advanceTimersByTimeAsync(1);
    expect(sockets.map((s) => s.url).sort()).toEqual(
      [broker.url, broker.url, direct.url, direct.url].sort(),
    );
    for (const socket of [broker, direct]) expect(socket.close).toHaveBeenCalledOnce();
    const again = sockets.slice(2).find((s) => s.url === broker.url);
    if (!again) throw new Error('missing relay');
    again.on.open();
    again.on.message('{"t":"ready"}');
    await vi.advanceTimersByTimeAsync(11000);
    expect(again.sent).not.toContain('{"t":"ping"}');
    const answer = line.call({ method: 'sessions' });
    again.on.message(
      JSON.stringify({
        t: 'msg',
        id: 1,
        box: sealMessage(other, 2, new Date(), {
          kind: 'response',
          id: 'call',
          result: { rows: [] },
        }),
      }),
    );
    expect(await answer).toEqual({ rows: [] });
    line.close();
  } finally {
    vi.useRealTimers();
  }
});

test('a handoff discovers and sends on the new relay before a remembered redial fails', async () => {
  vi.useFakeTimers();
  try {
    const { line, sockets, broker, other } = setup();
    line.nudge();
    expect(broker.close).toHaveBeenCalledOnce();
    const relay = sockets[2];
    if (!relay || relay.url !== broker.url) throw new Error('missing new relay');
    const answer = line.call({ method: 'sessions' });
    broker.on.close();
    expect(broker.sent).toHaveLength(1);
    relay.on.open();
    expect(relay.sent.map((raw) => JSON.parse(raw).t)).toEqual(['auth']);
    relay.on.message('{"t":"ready"}');
    expect(relay.sent).toHaveLength(3);
    await vi.advanceTimersByTimeAsync(1000);
    const asks = relay.sent
      .map((raw) => JSON.parse(raw))
      .filter((frame) => frame.t === 'send')
      .map(({ box }) => openMessage(other, box, 0))
      .map((opened) => (typeof opened === 'string' ? opened : opened.message));
    expect(asks).toEqual([
      { kind: 'direct', probe: true },
      { kind: 'request', id: 'call', call: { method: 'sessions' } },
      { kind: 'direct' },
    ]);
    const box = sealMessage(other, 2, new Date(), {
      kind: 'response',
      id: 'call',
      result: { rows: [] },
    });
    relay.on.message(JSON.stringify({ t: 'msg', id: 1, box }));
    await expect(answer).resolves.toEqual({ rows: [] });
    line.close();
  } finally {
    vi.useRealTimers();
  }
});

test('a held call times out on the direct socket that sent it and falls back', async () => {
  vi.useFakeTimers();
  try {
    const { line, sockets, other } = setup();
    line.close();
    line.connect();
    const relay = sockets[2];
    const saved = sockets[3];
    if (!relay || !saved) throw new Error('missing reconnect');
    relay.on.open();
    relay.on.message('{"t":"ready"}');
    saved.on.open();
    const hello = openMessage(other, JSON.parse(saved.sent[0] ?? '').box, 0);
    if (typeof hello === 'string') throw new Error('missing proof');
    const first = line.call({ method: 'sessions' }, 1000).catch((error) => error.reason);
    expect(saved.sent).toHaveLength(1);
    const box = sealMessage(other, 2, new Date(), hello.message);
    saved.on.message(JSON.stringify({ t: 'ready', box }));
    expect(saved.sent).toHaveLength(2);
    await vi.advanceTimersByTimeAsync(1000);
    expect(await first).toBe('timeout');
    expect(line.path()).toBe('relay');
    expect(saved.close).toHaveBeenCalledOnce();
    line.close();
  } finally {
    vi.useRealTimers();
  }
});

test('a responsive Broker cannot hide a Mac that stopped checking in, and closing stops both timers', async () => {
  vi.useFakeTimers();
  try {
    const { line, broker, direct, offline } = setup();
    direct.on.close();
    for (const age of [0, 4000, 8000]) {
      if (age) await vi.advanceTimersByTimeAsync(4000);
      broker.on.message(JSON.stringify({ t: 'presence', age }));
      if (age === 8000) broker.on.message('{"t":"pong"}');
    }
    await vi.advanceTimersByTimeAsync(1799);
    expect(offline).toHaveBeenLastCalledWith(false);
    await vi.advanceTimersByTimeAsync(201);
    expect(offline).toHaveBeenLastCalledWith(true);
    expect(broker.close).not.toHaveBeenCalled();
    line.close();
    const sent = broker.sent.length;
    await vi.advanceTimersByTimeAsync(15000);
    expect(broker.sent).toHaveLength(sent);
  } finally {
    vi.useRealTimers();
  }
});

test('a late relay cannot steal the direct path and a timeout cannot close its replacement', async () => {
  vi.useFakeTimers();
  try {
    const { line, broker, direct, sockets, other, offline } = setup();
    expect(broker.sent.map((raw) => JSON.parse(raw).t)).toEqual(['auth']);
    const stale = line.call({ method: 'sessions' }, 1000).catch((error) => error.reason);
    line.nudge();
    const relay = sockets[2];
    const next = sockets[3];
    if (!relay || !next) throw new Error('missing handoff sockets');
    next.on.open();
    const hello = openMessage(other, JSON.parse(next.sent[0] ?? '').box, 0);
    if (typeof hello === 'string') throw new Error('missing proof');
    next.on.message(
      JSON.stringify({
        t: 'ready',
        ping: true,
        box: sealMessage(other, 2, new Date(), hello.message),
      }),
    );
    await vi.advanceTimersByTimeAsync(1000);
    expect(await stale).toBe('timeout');
    expect(direct.close).toHaveBeenCalledOnce();
    expect(line.path()).toBe('lan');
    relay.on.open();
    relay.on.message('{"t":"ready","ping":true}');
    expect(relay.sent.map((raw) => JSON.parse(raw).t)).toEqual(['auth']);
    relay.on.close();
    expect(offline).toHaveBeenLastCalledWith(false);
    next.on.close();
    expect(offline).toHaveBeenLastCalledWith(true);
    line.close();
  } finally {
    vi.useRealTimers();
  }
});

test('queued calls survive slow relay authentication and a repeated address cannot downgrade its proof', async () => {
  vi.useFakeTimers();
  try {
    const { line, sockets, other, broker, direct } = setup();
    line.close();
    line.connect();
    const relay = sockets[2];
    const saved = sockets[3];
    if (!relay || !saved) throw new Error('missing reconnect');
    relay.on.open();
    saved.on.open();
    saved.on.message('{"t":"ready"}');
    const result = line.call({ method: 'sessions' }, 90000);
    await vi.advanceTimersByTimeAsync(15000);
    relay.on.message('{"t":"ready"}');
    const receipts = relay.sent
      .map((raw) => JSON.parse(raw))
      .filter((f) => f.t === 'send')
      .map((f) => openMessage(other, f.box, 0));
    const seqs = receipts.map((m) => (typeof m === 'string' ? 0 : m.seq));
    expect(seqs.length).toBeGreaterThanOrEqual(2);
    expect(seqs[1]).toBeGreaterThan(seqs[0] ?? 0);
    const offer = sealMessage(other, 2, new Date(), {
      kind: 'direct',
      port: 1234,
      hosts: ['192.168.1.2'],
      verifies: true,
    });
    relay.on.message(JSON.stringify({ t: 'msg', id: 2, box: offer }));
    const again = sockets[4];
    if (!again) throw new Error('missing advertised retry');
    expect(again.url).toBe(direct.url);
    again.on.open();
    again.on.message('{"t":"ready"}');
    expect(again.close).toHaveBeenCalledOnce();
    expect(line.path()).toBe('relay');
    relay.on.message(
      JSON.stringify({
        t: 'msg',
        id: 3,
        box: sealMessage(other, 3, new Date(), {
          kind: 'response',
          id: 'call',
          result: { rows: [] },
        }),
      }),
    );
    expect(await result).toEqual({ rows: [] });
    expect(broker.close).toHaveBeenCalledOnce();
    line.close();
  } finally {
    vi.useRealTimers();
  }
});
