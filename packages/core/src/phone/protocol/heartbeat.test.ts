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
