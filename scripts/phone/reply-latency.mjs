// How long the phone's calls to the Mac take (#1128, #1129, #1325): a Node phone on the real request
// layer (core's dist: joinPairing, phoneLine), against the deployed Broker or one of `wrangler dev`.
// The Mac's half is mac-side.mjs: seed it, pair, and leave its `tap` running. Build core first
// (pnpm --filter @mesa/core build), and set MEASURE_DIR to the folder mac-side.mjs seeded; a second
// computer needs only seed.json and pairing.json of it.
//
//   node scripts/phone/reply-latency.mjs join <link>   joins the pairing `mesa phone pair --json` gave
//   node scripts/phone/reply-latency.mjs <mode>...     measures, in that order:
//     open    a fresh line, until it lists the sessions, and until a direct path takes a call
//     calls   TRIALS `sessions` calls in a row
//     each    sessions, session (short, 7 MB), prompt, changes and send, ROUNDS times each
//     push    a reply landing on the Mac, and a session's state changing, until the phone has it
//     big     the largest picture the phone is sent, in about 134 parts
//     dead    the first call after the Mac's Broker socket died with no close
//     watch   MINUTES of what an open app asks, with a reply landing every LAND_S, for its frames
//     http    the Broker's own time: its edge, its Worker, the pairing's object, a stored box
//
// MEASURE_BROKER is the Broker the phone uses, in place of the link's (which is the Mac's tap).
// MEASURE_PATH=relay never dials the Mac; MEASURE_PATH=away dials it and hears nothing, as a phone
// on another network does; else the Mac's own socket is used when it answers (ADR-0028). Prints a
// median and a max for each, and writes every time and frame to phone-<path>-<LABEL>.json.
import { randomUUID } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const core = resolve(import.meta.dirname, '../../packages/core/dist/phone/protocol/index.js');
const p = await import(core);

const dir = process.env.MEASURE_DIR;
const [first, ...rest] = process.argv.slice(2);
if (!process.env.MESA_PROFILE || process.env.MESA_PROFILE === 'default' || !dir || !first) {
  console.error('set MEASURE_DIR and a throwaway MESA_PROFILE; usage: join <link> | <mode>...');
  process.exit(2);
}
const setting = (name, fallback) => Number(process.env[name] ?? fallback);
const file = (name) => join(dir, name);
const read = (name) => JSON.parse(readFileSync(file(name), 'utf8'));
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const now = () => performance.timeOrigin + performance.now();

if (first === 'join') {
  const link = p.parsePairingLink(rest[0] ?? '');
  if (!link) throw new Error('not a pairing link');
  const parsed = { ...link, broker: process.env.MEASURE_BROKER ?? link.broker };
  const joined = await p.joinPairing(p.pairingClient(fetch, parsed.broker), parsed, new Date());
  writeFileSync(file('pairing.json'), JSON.stringify(joined), { mode: 0o600 });
  process.exit(0);
}
if (!existsSync(file('pairing.json'))) throw new Error('join the pairing first');
const pairing = read('pairing.json');
if (process.env.MEASURE_BROKER) pairing.broker = process.env.MEASURE_BROKER;
const { short, long } = read('seed.json');
const network = process.env.MEASURE_PATH ?? 'direct';

const frames = [];
/** The runtime's WebSocket, noting each frame's time, size and (from the Broker) id and time. */
const connect = (url, on) => {
  const relay = url.includes('/pairings/');
  if (!relay && network !== 'direct') {
    if (network === 'relay') setTimeout(on.close, 0);
    return { send: () => {}, close: () => {} };
  }
  const noted = (way) => (data) => {
    const { t, id, at, box } = JSON.parse(data);
    frames.push({ t: now(), way, relay, frame: t, id, at, size: box?.length });
  };
  const [out, into] = [noted('out'), noted('in')];
  const socket = p.webSocketConnect(url, {
    ...on,
    message: (data) => {
      into(data);
      on.message(data);
    },
  });
  return {
    send: (data) => {
      out(data);
      socket.send(data);
    },
    close: socket.close,
  };
};

const updates = new Set();
function openLine() {
  let wanted = true;
  const opened = p.phoneLine(
    { connect, now: () => new Date(), wait, newId: randomUUID },
    { ...pairing, token: pairing.phoneToken, keys: p.phoneKeys(pairing) },
    {
      message: (message) => {
        if (message.kind === 'update') for (const hear of updates) hear(message);
      },
      closed: () => setTimeout(() => wanted && opened.connect(), 1000),
      taken: (seq) => {
        pairing.takenSeq = seq;
        writeFileSync(file('pairing.json'), JSON.stringify(pairing), { mode: 0o600 });
      },
    },
  );
  opened.connect();
  return {
    ...opened,
    close: () => {
      wanted = false;
      opened.close();
    },
  };
}

const results = {};
/** Times `run` under `name`: its milliseconds, or why it failed, with when it ran. */
async function time(name, run, more = {}) {
  const from = now();
  const error = await run().then(
    () => undefined,
    (failed) => failed.reason ?? failed.message,
  );
  const to = now();
  results[name] ??= [];
  results[name].push({ from, to, ms: Math.round(to - from), ...more, ...(error ? { error } : {}) });
}
/** Resolves with the first update `hit` takes; fails after 30 s. */
const heard = (hit) =>
  new Promise((done, fail) => {
    const hear = (message) => {
      if (!hit(message)) return;
      updates.delete(hear);
      clearTimeout(late);
      done();
    };
    const late = setTimeout(() => {
      updates.delete(hear);
      fail(new Error('not heard'));
    }, 30_000);
    updates.add(hear);
  });

let line;
const session = (id) => ({ method: 'session', id, replies: 20 });
/** Tells the invented agent what to do to session `name`; it does it 1.5 s later. */
const tell = (what, mark, name = 'short') =>
  line.call({ method: 'send', id: short.id, text: `${what} ${mark} ${name}` });

const modes = {
  async open() {
    for (let n = 0; n < setting('OPENS', 5); n++) {
      line?.close();
      await wait(1000);
      const from = now();
      await time('open to sessions', () => {
        line = openLine();
        return line.call({ method: 'sessions' });
      });
      while (network === 'direct' && line.path() === 'relay' && now() - from < 5000) await wait(5);
      if (line.path() === 'relay') continue;
      await line.call({ method: 'sessions' });
      results['open to first direct call'] ??= [];
      results['open to first direct call'].push({ from, to: now(), ms: Math.round(now() - from) });
    }
  },
  async calls() {
    for (let n = 0; n < setting('TRIALS', 50); n++)
      await time('calls in a row', () => line.call({ method: 'sessions' }));
  },
  async each() {
    const calls = {
      sessions: { method: 'sessions' },
      'session, short': session(short.id),
      'session, 7 MB': session(long.id),
      prompt: { method: 'prompt', id: long.id },
      changes: { method: 'changes', id: short.id },
      send: { method: 'send', id: short.id, text: 'Chart the tide' },
    };
    for (let n = 0; n < setting('ROUNDS', 10); n++)
      for (const [name, call] of Object.entries(calls)) await time(name, () => line.call(call));
  },
  async push() {
    for (const [name, which, one] of [
      ['push, short', 'short', short],
      ['push, 7 MB', 'long', long],
    ]) {
      await line.call({ method: 'watch', id: one.id, replies: 20 });
      for (let n = 0; n < setting('PUSHES', 8); n++) {
        const mark = `mark-${randomUUID()}`;
        // In a reply: the window's tail shows the mark as soon as it is typed.
        const hit = heard((message) =>
          message.watched?.some((each) =>
            JSON.stringify(each.detail?.replies ?? '').includes(mark),
          ),
        );
        hit.catch(() => undefined);
        await tell('land', mark, which);
        await time(name, () => hit, { mark });
      }
      await line.call({ method: 'unwatch', id: one.id });
    }
    for (let n = 0; n < setting('PUSHES', 8); n++) {
      await line.call({ method: 'sessions' });
      const mark = `mark-${randomUUID()}`;
      const hit = heard((message) =>
        message.rows.some((row) => row.id === short.id && row.state === 'working'),
      );
      hit.catch(() => undefined);
      await tell('board', mark);
      await time('board change', () => hit, { mark });
      await wait(12_000);
    }
  },
  async big() {
    const picture = { method: 'file', id: short.id, path: 'chart.png' };
    for (let n = 0; n < setting('BIGS', 3); n++)
      await time('400 KB picture', () => line.call(picture, 30_000));
  },
  async dead() {
    await tell('dead', 'now');
    await wait(3000);
    const from = now();
    for (let answered = false; !answered && now() - from < 400_000; )
      await time('after a dead socket', () =>
        line.call({ method: 'sessions' }).then(() => {
          answered = true;
        }),
      );
  },
  async watch() {
    const until = now() + setting('MINUTES', 6) * 60_000;
    const landEvery = setting('LAND_S', 0) * 1000;
    results.watch = [{ from: now(), to: until }];
    let landed = now();
    while (now() < until) {
      // What the Agents tab and an open session ask each minute (useAgentsLive, useSessionWatch).
      const minute = now() + 60_000;
      for (const call of [
        { method: 'sessions' },
        { method: 'gates' },
        { method: 'watch', id: short.id, replies: 20 },
        session(short.id),
      ])
        await line.call(call).catch((failed) => console.log('watch:', call.method, failed.message));
      while (now() < Math.min(minute, until)) {
        await wait(200);
        if (!landEvery || now() - landed < landEvery) continue;
        landed = now();
        await tell('land', `mark-${randomUUID()}`).catch(() => undefined);
      }
    }
  },
  async http() {
    const at = `${pairing.broker}/pairings/${pairing.pairingId}`;
    const get = (url, token) =>
      fetch(url, { headers: token ? { authorization: `Bearer ${token}` } : {} }).then((answer) =>
        answer.arrayBuffer(),
      );
    const asks = {
      'edge only': () => get(`${pairing.broker}/cdn-cgi/trace`),
      'Worker only': () => get(`${pairing.broker}/about`),
      'object, reads only': () => get(at, 'none'),
      'object, one write': () => get(at, pairing.phoneToken),
    };
    for (const ask of Object.values(asks)) await ask();
    for (let n = 0; n < setting('ROUNDS', 10); n++)
      for (const [name, ask] of Object.entries(asks)) await time(`http, ${name}`, ask);
  },
};

const unknown = [first, ...rest].filter((mode) => !modes[mode]);
if (unknown.length) throw new Error(`no mode ${unknown}`);
for (const mode of [first, ...rest]) {
  if (!line && !['open', 'http'].includes(mode)) {
    line = openLine();
    await line.call({ method: 'sessions' });
    // The Mac's answer to the phone's ask starts the direct dial; give it a moment to open.
    for (let n = 0; n < 30 && network === 'direct' && line.path() === 'relay'; n++) await wait(100);
  }
  await modes[mode]();
}
const path = line?.path() ?? 'relay';
for (const [name, times] of Object.entries(results)) {
  if (name === 'watch') {
    const { from, to } = times[0];
    const sent = frames.filter((f) => f.relay && f.way === 'out' && f.t >= from && f.t < to).length;
    console.log(
      JSON.stringify({ name, path, sent, sentPerHour: Math.round((sent * 3600000) / (to - from)) }),
    );
    continue;
  }
  const got = times.filter((each) => !each.error && each.ms !== undefined).map((each) => each.ms);
  got.sort((a, b) => a - b);
  const [median, max] = [got[Math.floor(got.length / 2)], got.at(-1)];
  const failed = times.length - got.length;
  console.log(JSON.stringify({ name, path, n: times.length, failed, median, max }));
}
writeFileSync(
  file(`phone-${network}-${process.env.LABEL ?? first}.json`),
  JSON.stringify({ network, path, results, frames }),
);
line?.close();
process.exit(0);
