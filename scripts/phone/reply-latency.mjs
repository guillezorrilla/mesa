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
//     dead    relay only, unverified until latency-report matches the tap interruption
//     watch   MINUTES of what an open app asks, with a reply landing every LAND_S, for its frames
//     http    the Broker's own time: its edge, its Worker, the pairing's object, a stored box
//
// Set MEASURE_BROKER to the upstream origin when joining via the Mac's loopback tap.
// MEASURE_PATH=relay never dials the Mac; MEASURE_PATH=away dials it and hears nothing, as a phone
// on another network does; else the Mac's own socket is used when it answers (ADR-0028). Prints a
// median and a max for each, and writes every time and frame to phone-<path>-<LABEL>.json.
import { randomUUID } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

function upstream(env, saved, joining) {
  const url = URL.parse(env.MEASURE_BROKER ?? saved);
  const local = url && ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname);
  const tapPort = env.TAP_PORT ?? '4817';
  if (
    local &&
    (!env.MEASURE_BROKER || url.port === tapPort || (joining && url.port === new URL(saved).port))
  )
    throw new Error('set MEASURE_BROKER to the upstream Broker origin, separate from the Mac tap');
  if (
    !url ||
    url.href !== `${url.origin}/` ||
    (url.protocol !== 'https:' && !(local && url.protocol === 'http:'))
  )
    throw new Error('MEASURE_BROKER must be an HTTPS origin or a local HTTP origin');
  return url.origin;
}

const reason = (error) => error?.reason || error?.message || String(error);
const pathOf = (paths) => {
  const unique = new Set(paths);
  return unique.size > 1 ? 'mixed' : (paths[0] ?? 'unknown');
};

export async function measure(p, env, [first, ...rest], fetch) {
  const dir = env.MEASURE_DIR;
  if (!env.MESA_PROFILE || env.MESA_PROFILE === 'default' || !dir || !first)
    throw new Error('set MEASURE_DIR and a throwaway MESA_PROFILE; usage: join <link> | <mode>...');
  const setting = (name, fallback) => Number(env[name] ?? fallback);
  const file = (name) => join(dir, name);
  const read = (name) => JSON.parse(readFileSync(file(name), 'utf8'));
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  const now = () => performance.timeOrigin + performance.now();

  if (first === 'join') {
    const link = p.parsePairingLink(rest[0] ?? '');
    if (!link) throw new Error('not a pairing link');
    const parsed = { ...link, broker: upstream(env, link.broker, true) };
    const joined = await p.joinPairing(p.pairingClient(fetch, parsed.broker), parsed, new Date());
    writeFileSync(file('pairing.json'), JSON.stringify(joined), { mode: 0o600 });
    return;
  }
  if (!existsSync(file('pairing.json'))) throw new Error('join the pairing first');
  const pairing = read('pairing.json');
  pairing.broker = upstream(env, pairing.broker, false);
  const { short, long } = read('seed.json');
  const network = env.MEASURE_PATH ?? 'direct';

  if ([first, ...rest].includes('dead') && network !== 'relay')
    throw new Error('dead requires MEASURE_PATH=relay');

  const frames = [];
  let line;
  let receivedOn;
  let probe;
  let keys;
  function newId() {
    const id = randomUUID();
    if (probe) probe.id = id;
    return id;
  }
  /** The runtime's WebSocket, noting each frame's time, size and (from the Broker) id and time. */
  const connect = (url, on) => {
    const relay = url.includes('/pairings/');
    if (!relay && network !== 'direct') {
      if (network === 'relay') setTimeout(on.close, 0);
      return { send: () => {}, close: () => {} };
    }
    const noted = (way) => (data) => {
      const { t, id, at, box } = JSON.parse(data);
      const carriesMessage = t === 'send' || t === 'msg';
      const path = relay ? 'relay' : carriesMessage ? line.path() : 'direct';
      const frame = { t: now(), way, relay, path, frame: t, id, at, size: box?.length };
      frames.push(frame);
      if (way === 'in') receivedOn = path;
      if (probe?.id && box && carriesMessage) probe.boxes.push({ frame, box });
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
    keys = p.phoneKeys(pairing);
    const opened = p.phoneLine(
      { connect, now: () => new Date(), wait, newId },
      { ...pairing, token: pairing.phoneToken, keys },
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
  // Inspect only this call's boxes after stopping the clock. Discovery and updates can interleave
  // with a reply, and the line may already have switched paths. No box goes into the log.
  function rpcPath({ id, boxes }) {
    const paths = [];
    const outgoing = { ...keys, open: keys.seal };
    for (const { frame, box } of boxes) {
      const opened = p.openMessage(frame.way === 'out' ? outgoing : keys, box, 0);
      if (opened.message?.id !== id) continue;
      frame.rpcId = id;
      paths.push(frame.path);
    }
    return pathOf(paths);
  }

  async function time(name, run, more = {}) {
    const from = more.from ?? now();
    probe = { boxes: [] };
    let error;
    let answer;
    try {
      answer = await run();
    } catch (failed) {
      error = reason(failed);
    }
    const to = now();
    const path = probe.id ? rpcPath(probe) : (answer?.path ?? 'unknown');
    const sample = { from, to, ms: Math.round(to - from), path, rpcId: probe.id, error, ...more };
    probe = undefined;
    results[name] ??= [];
    results[name].push(sample);
    return !error;
  }
  /** Resolves with the first update `hit` takes; fails after 30 s. */
  const heard = (hit) =>
    new Promise((done, fail) => {
      const hear = (message) => {
        if (!hit(message)) return;
        updates.delete(hear);
        clearTimeout(late);
        done({ path: receivedOn });
      };
      const late = setTimeout(() => {
        updates.delete(hear);
        fail(new Error('not heard'));
      }, 30_000);
      updates.add(hear);
    });

  let operation;
  function control(call, label = call.method) {
    operation = label;
    return line.call(call);
  }
  const list = () => line.call({ method: 'sessions' });
  const session = (id) => ({ method: 'session', id, replies: 20 });
  /** Tells the invented agent what to do to session `name`; it does it 1.5 s later. */
  const tell = (what, mark, name = 'short') =>
    control({ method: 'send', id: short.id, text: `${what} ${mark} ${name}` }, `tell ${what}`);

  const modes = {
    async open() {
      for (let n = 0; n < setting('OPENS', 5); n++) {
        line?.close();
        await wait(1000);
        const from = now();
        line = openLine();
        await time('open to sessions', list, { from });
        while (network === 'direct' && line.path() === 'relay' && now() - from < 5000)
          await wait(5);
        if (line.path() === 'relay') continue;
        await time('open to first direct call', list, { from });
      }
    },
    async calls() {
      for (let n = 0; n < setting('TRIALS', 50); n++) await time('calls in a row', list);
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
        await control({ method: 'watch', id: one.id, replies: 20 });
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
        await control({ method: 'unwatch', id: one.id });
      }
      for (let n = 0; n < setting('PUSHES', 8); n++) {
        await control({ method: 'sessions' });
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
      const mark = `mark-${randomUUID()}`;
      const sent = await tell('dead', mark);
      if (sent.status !== 'sent') throw new Error(`dead command was ${sent.status}`);
      await wait(3000);
      const from = now();
      while (now() - from < 400_000) {
        const answered = await time('after a dead socket', list, { mark, verified: false });
        if (answered) break;
      }
    },
    async watch() {
      const from = now();
      const until = from + setting('MINUTES', 6) * 60_000;
      const landEvery = setting('LAND_S', 0) * 1000;
      const read = (call) =>
        line.call(call).catch((failed) => console.log('watch:', call.method, reason(failed)));
      // useInboxLive/mayNotify reads again when any changed row is outside the working group.
      const refresh = ({ rows }) => {
        if (rows.some(({ state }) => !p.BUSY_STATES.has(state))) void read({ method: 'inbox' });
      };
      updates.add(refresh);
      let landed = from;
      try {
        while (now() < until) {
          // What the Agents tab and an open session ask each minute (useAgentsLive, useSessionWatch).
          const minute = now() + p.REWATCH_MS;
          for (const call of [
            { method: 'sessions' },
            { method: 'gates' },
            { method: 'inbox' },
            { method: 'watch', id: short.id, replies: 20 },
            session(short.id),
          ])
            await read(call);
          while (now() < Math.min(minute, until)) {
            await wait(200);
            if (!landEvery || now() - landed < landEvery) continue;
            landed = now();
            await tell('land', `mark-${randomUUID()}`).catch(() => undefined);
          }
        }
      } finally {
        updates.delete(refresh);
        const to = Math.min(now(), until);
        const paths = frames
          .filter((f) => f.t >= from && f.t < to && ['send', 'msg'].includes(f.frame))
          .map((f) => f.path);
        results.watch ??= [];
        results.watch.push({ from, to, path: pathOf(paths) });
      }
    },
    async http() {
      const at = `${pairing.broker}/pairings/${pairing.pairingId}`;
      const get = async (url, token, expected = 200) => {
        const answer = await fetch(url, {
          redirect: 'manual',
          headers: token ? { authorization: `Bearer ${token}` } : {},
        });
        await answer.arrayBuffer();
        if (answer.status !== expected)
          throw new Error(`HTTP ${answer.status}, expected ${expected}`);
      };
      const asks = {
        'edge only': () => get(`${pairing.broker}/cdn-cgi/trace`),
        'Worker only': () => get(`${pairing.broker}/about`),
        'object, reads only': () => get(at, 'none', 401),
        'object, one write': () => get(at, pairing.phoneToken),
      };
      for (const [name, ask] of Object.entries(asks)) {
        operation = `warm up ${name}`;
        await ask();
      }
      for (let n = 0; n < setting('ROUNDS', 10); n++)
        for (const [name, ask] of Object.entries(asks))
          await time(`http, ${name}`, ask, { path: 'http' });
    },
  };

  const unknown = [first, ...rest].filter((mode) => !Object.hasOwn(modes, mode));
  if (unknown.length) throw new Error(`no mode ${unknown}`);
  let mode;
  let aborted;
  try {
    for (mode of [first, ...rest]) {
      operation = 'open line';
      if (!line && !['open', 'http'].includes(mode)) {
        line = openLine();
        await control({ method: 'sessions' });
        // The Mac's answer to the phone's ask starts the direct dial; give it a moment to open.
        for (let n = 0; n < 30 && network === 'direct' && line.path() === 'relay'; n++)
          await wait(100);
      }
      operation = mode;
      await modes[mode]();
    }
  } catch (error) {
    aborted = { mode, operation, error: reason(error) };
    throw error;
  } finally {
    const path = pathOf(
      Object.values(results)
        .flat()
        .map((sample) => sample.path),
    );
    writeFileSync(
      file(`phone-${network}-${env.LABEL ?? first}.json`),
      JSON.stringify({ network, path, results, frames, aborted }),
      { mode: 0o600 },
    );
    line?.close();
    summarize(results, frames);
  }
}

function summarize(results, frames) {
  for (const [name, samples] of Object.entries(results)) {
    if (name === 'watch') {
      for (const { from, to, path } of samples) {
        const sent = frames.filter(
          (f) => f.relay && f.way === 'out' && f.t >= from && f.t < to,
        ).length;
        console.log(
          JSON.stringify({
            name,
            path,
            sent,
            sentPerHour: Math.round((sent * 3600000) / (to - from)),
          }),
        );
      }
      continue;
    }
    for (const [path, times] of Object.entries(Object.groupBy(samples, (sample) => sample.path))) {
      const got = times.filter((each) => !each.error).map((each) => each.ms);
      got.sort((a, b) => a - b);
      const [median, max] = [got[Math.floor(got.length / 2)], got.at(-1)];
      const stats =
        times[0].verified === false
          ? { status: 'unverified until latency-report' }
          : { median, max };
      const failed = times.length - got.length;
      console.log(JSON.stringify({ name, path, n: times.length, failed, ...stats }));
    }
  }
}

if (import.meta.main) {
  const core = resolve(import.meta.dirname, '../../packages/core/dist/phone/protocol/index.js');
  try {
    await measure(await import(core), process.env, process.argv.slice(2), fetch);
    process.exit(0);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
