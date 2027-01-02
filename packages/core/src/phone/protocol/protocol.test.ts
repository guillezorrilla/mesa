import {
  createCipheriv,
  createPrivateKey,
  createPublicKey,
  diffieHellman,
  hkdfSync,
} from 'node:crypto';
import { expect, test } from 'vitest';
import { openMessage, sealMessage } from './envelope.js';
import { formatPairingLink, parsePairingLink } from './link.js';
import { callResults, phoneCall } from './rpc.js';
import { base64url, fromBase64url, newKeyPair, newSecret, open, seal, sideKeys } from './seal.js';
import vectors from './vectors.json' with { type: 'json' };

const bytes = (text: string) => fromBase64url(text) as Uint8Array;
const macKeys = () =>
  sideKeys({
    side: 'mac',
    privateKey: vectors.macPrivateKey,
    peerPublicKey: vectors.phonePublicKey,
    pairingId: vectors.pairingId,
  });
const phoneKeys = () =>
  sideKeys({
    side: 'phone',
    privateKey: vectors.phonePrivateKey,
    peerPublicKey: vectors.macPublicKey,
    pairingId: vectors.pairingId,
  });

test('the vectors hold: both sides derive the same keys and the box seals to the same bytes', () => {
  expect(base64url(macKeys().seal)).toBe(vectors.macToPhoneKey);
  expect(base64url(macKeys().open)).toBe(vectors.phoneToMacKey);
  expect(phoneKeys().open).toEqual(macKeys().seal);
  expect(phoneKeys().seal).toEqual(macKeys().open);
  expect(seal(macKeys().seal, vectors.pairingId, vectors.plaintext, bytes(vectors.nonce))).toBe(
    vectors.macToPhoneBox,
  );
  expect(open(phoneKeys().open, vectors.pairingId, vectors.macToPhoneBox)).toBe(vectors.plaintext);
});

test("the vectors agree with Node's own X25519, HKDF and ChaCha20-Poly1305, a second implementation", () => {
  const key = (d: string | undefined, x: string) =>
    ({ key: { kty: 'OKP', crv: 'X25519', x, ...(d ? { d } : {}) }, format: 'jwk' }) as const;
  const shared = diffieHellman({
    privateKey: createPrivateKey(key(vectors.macPrivateKey, vectors.macPublicKey)),
    publicKey: createPublicKey(key(undefined, vectors.phonePublicKey)),
  });
  const macToPhone = Buffer.from(
    hkdfSync('sha256', shared, vectors.pairingId, 'mesa-phone/v1 mac-to-phone', 32),
  );
  expect(base64url(macToPhone)).toBe(vectors.macToPhoneKey);
  const cipher = createCipheriv('chacha20-poly1305', macToPhone, bytes(vectors.nonce), {
    authTagLength: 16,
  });
  cipher.setAAD(Buffer.from(`mesa-phone/v1 ${vectors.pairingId}`));
  const sealed = Buffer.concat([
    bytes(vectors.nonce),
    cipher.update(vectors.plaintext),
    cipher.final(),
    cipher.getAuthTag(),
  ]);
  expect(base64url(sealed)).toBe(vectors.macToPhoneBox);
});

test('a flipped byte, the wrong direction, another pairing or a replayed seq does not open', () => {
  const box = sealMessage(macKeys(), 3, new Date(0), {
    kind: 'text',
    text: 'hi',
  });
  const flipped = bytes(box);
  flipped[20] = (flipped[20] ?? 0) ^ 1;
  expect(openMessage(phoneKeys(), base64url(flipped), 0)).toBe('unreadable');
  expect(openMessage(macKeys(), box, 0)).toBe('unreadable');
  expect(openMessage({ ...phoneKeys(), pairingId: 'AnotherPairing00000000' }, box, 0)).toBe(
    'unreadable',
  );
  expect(openMessage(phoneKeys(), box, 3)).toBe('replayed');
  expect(openMessage(phoneKeys(), box, 2)).toEqual({
    seq: 3,
    at: '1970-01-01T00:00:00.000Z',
    message: { kind: 'text', text: 'hi' },
  });
  expect(openMessage(phoneKeys(), 'not base64!', 0)).toBe('unreadable');
  expect(openMessage(phoneKeys(), seal(macKeys().seal, vectors.pairingId, '{"v":1}'), 0)).toBe(
    'unreadable',
  );
});

test('a pairing link round-trips, and a link with a bad broker, key or version is not one', () => {
  const link = {
    broker: 'https://mesa-broker.example.dev',
    pairingId: 'AbCdEfGhIjKlMnOpQrStUv',
    secret: newSecret(),
    macKey: newKeyPair().publicKey,
  };
  const text = formatPairingLink(link);
  expect(text.startsWith('mesa://pair?v=1&')).toBe(true);
  expect(parsePairingLink(` ${text}\n`)).toEqual(link);
  expect(parsePairingLink(text.replace('https%3A', 'http%3A'))).toBeUndefined();
  expect(
    parsePairingLink(formatPairingLink({ ...link, broker: 'http://localhost:8787' }))?.broker,
  ).toBe('http://localhost:8787');
  expect(parsePairingLink(formatPairingLink({ ...link, macKey: 'short' }))).toBeUndefined();
  expect(parsePairingLink(text.replace('v=1', 'v=2'))).toBeUndefined();
  expect(parsePairingLink('https://example.com')).toBeUndefined();
  const named = { ...link, name: 'Studio (work)' };
  expect(parsePairingLink(formatPairingLink(named))).toEqual(named);
});

test("a listed row's agent and parent are optional, so an older Mac's row still reads", () => {
  const row = {
    id: 'w1',
    title: 'Show the tide legend',
    project: null,
    state: 'working',
    since: '2026-12-01T10:00:00.000Z',
    context: null,
    unread: false,
  };
  const crewed = {
    ...row,
    agent: 'codex',
    parent: 'c1',
    report: { kind: 'question' },
    asking: true,
  };
  expect(callResults.sessions.parse({ rows: [row, crewed] }).rows).toEqual([row, crewed]);
});

test('a bot from an older Mac still reads, and its new calls are only for a Mac that says it takes them', () => {
  const row = { id: 't1', title: 'Pay button', gate: 'g1' };
  const older = {
    bots: [
      {
        id: 'b1',
        name: 'scout',
        purpose: '',
        home: null,
        needsYou: 1,
        needs: [row],
        inProgress: [],
      },
    ],
  };
  expect(callResults.bots.parse(older)).toEqual(older);
  expect(callResults.bots.parse({ ...older, acts: true }).acts).toBe(true);
  const gate = { id: 'g1', question: 'Ship?', options: [], task: 'Pay', coordinator: null };
  expect(callResults.gates.parse({ gates: [gate] }).gates).toEqual([gate]);
  const start = {
    method: 'bot-start',
    bot: 'b1',
    text: 'Hi',
    separate: false,
    key: 'k'.repeat(36),
  };
  expect(phoneCall.parse(start)).toEqual(start);
  expect(phoneCall.safeParse({ ...start, key: 'short' }).success).toBe(false);
  expect(phoneCall.safeParse({ ...start, text: '' }).success).toBe(false);
  // One that takes those of a Schedule, a memory and a group says so with its groups.
  expect(callResults.bots.parse({ ...older, acts: true, groups: [] }).groups).toEqual([]);
  const post = { method: 'bot-group-post', id: 'g1', text: 'Hi', to: 'scout', key: start.key };
  expect(phoneCall.parse(post)).toEqual(post);
  expect(phoneCall.safeParse({ ...post, text: 'x'.repeat(8_001) }).success).toBe(false);
  expect(phoneCall.safeParse({ ...post, key: undefined }).success).toBe(false);
});

test('every phone call has its own method name, as each family adds its calls to one union', () => {
  const methods = phoneCall.options.map((call) => call.shape.method.value);
  expect(methods.filter((m, i) => methods.indexOf(m) !== i)).toEqual([]);
  expect(Object.keys(callResults).sort()).toEqual([...methods].sort());
});

test('chat search has bounded queries and an exclusive earlier page', () => {
  const request = { method: 'chat-search', id: 'harbor', query: 'arrival' };
  expect(phoneCall.parse(request)).toEqual(request);
  expect(phoneCall.safeParse({ ...request, query: 'a'.repeat(201) }).success).toBe(false);
  expect(phoneCall.safeParse({ ...request, before: 0 }).success).toBe(false);
  const page = {
    hits: [{ from: 'you', at: null, text: 'Earlier arrival', clipped: false, start: 8, end: 15 }],
    before: 23,
    offset: 1800,
  };
  expect(callResults['chat-search'].parse(page)).toEqual(page);
  expect(
    callResults['chat-search'].safeParse({ ...page, hits: [{ ...page.hits[0], end: 16 }] }).success,
  ).toBe(false);
  const next = { ...request, before: page.before, offset: page.offset };
  expect(phoneCall.parse(next)).toEqual(next);
  expect(phoneCall.safeParse({ ...request, offset: 1 }).success).toBe(false);
  expect(callResults['chat-search'].safeParse({ ...page, offset: 0 }).success).toBe(false);
});

test('phone model changes carry one selection and keep the confirmed per-model choices', () => {
  const call = { method: 'set-settings', id: 'tides' };
  expect(phoneCall.safeParse(call).success).toBe(false);
  expect(phoneCall.safeParse({ ...call, model: 'neon', effort: 'max' }).success).toBe(false);
  for (const selection of [{ model: 'neon' }, { effort: 'deep' }]) {
    expect(phoneCall.parse({ ...call, ...selection })).toEqual({ ...call, ...selection });
  }
  for (const agent of ['claude', 'codex', 'antigravity']) {
    const active = {
      agent,
      model: 'neon',
      models: ['neon', 'argon'],
      modelLabels: { neon: 'Neon' },
      effort: 'low',
      efforts: ['low', 'deep'],
    };
    expect(callResults.settings.parse(active)).toEqual(active);
    expect(
      callResults['set-settings'].parse({ ...active, effortQueued: 'deep' }).effortQueued,
    ).toBe('deep');
  }
});
