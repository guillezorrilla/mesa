// The Mac's half of the phone timings (#1325, reply-latency.mjs is the phone's half): invented
// sessions in a throwaway profile, and a tap between its Phone listener (the one `mesa phone status`
// installs once the phone joined) and the Broker that notes when each box passed, so a call's time
// can be split per hop. Needs MESA_PROFILE (never default) and MEASURE_DIR, a folder that stays
// until the last run:
//
//   node scripts/phone/mac-side.mjs seed     a project, 30 sessions, a short and a 7 MB transcript
//   node scripts/phone/mac-side.mjs tap      the tap, until Ctrl-C, from before `mesa phone pair` on
//
// The tap is the Mac's Broker address, http://127.0.0.1:TAP_PORT (pair with MESA_BROKER_URL set to
// it), and passes everything on to MEASURE_BROKER. It writes sizes, ids and times to mac.jsonl,
// never a box. In the short session's window runs `agent`: a line the phone sends there makes it write
// a reply or a hook event as an agent does, or tells the tap to let its sockets die with no close.
// The long one's shows a permission prompt.
import { execFileSync } from 'node:child_process';
import { randomBytes, randomUUID } from 'node:crypto';
import {
  appendFileSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { createServer } from 'node:http';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { connect } from 'node:tls';

const profile = process.env.MESA_PROFILE;
const dir = process.env.MEASURE_DIR;
const broker = new URL(process.env.MEASURE_BROKER ?? 'https://broker.mesaai.dev');
const port = Number(process.env.TAP_PORT ?? 4817);
if (!profile || !/^[a-z0-9-]+$/.test(profile) || profile === 'default' || !dir) {
  console.error('set MESA_PROFILE (a throwaway profile, not default) and MEASURE_DIR');
  process.exit(2);
}
const file = (name) => join(dir, name);
const sessions = join(homedir(), '.mesa', profile, 'sessions');
const now = () => performance.timeOrigin + performance.now();
const note = (fields) =>
  appendFileSync(file('mac.jsonl'), `${JSON.stringify({ t: now(), ...fields })}\n`);

/** Mesa under this profile alone: nothing of the session this runs in reaches it. */
const env = Object.fromEntries(
  Object.entries(process.env).filter(([name]) => !/^(MESA_|TMUX|CLAUDE)/.test(name)),
);
env.MESA_PROFILE = profile;
const mesa = (...args) =>
  JSON.parse(execFileSync('mesa', [...args, '--json'], { env, encoding: 'utf8' })).data;

const line = (sessionId, cwd, type, content) => ({
  type,
  uuid: randomUUID(),
  sessionId,
  timestamp: new Date().toISOString(),
  cwd,
  message: { role: type, content },
});
const words = 'the tide table lists each harbour with its high and low water for the week ';

/** A transcript of about `bytes`: prompts, tool calls with their output, and replies. */
function transcript(id, cwd, bytes) {
  const lines = [];
  for (let size = 0, n = 0; size < bytes || n < 6; n++) {
    const tool = `toolu_${n}`;
    const turn = [
      line(id, cwd, 'user', `Chart harbour ${n}`),
      line(id, cwd, 'assistant', [
        { type: 'tool_use', id: tool, name: 'Bash', input: { command: `cat tides/${n}.txt` } },
      ]),
      line(id, cwd, 'user', [
        { type: 'tool_result', tool_use_id: tool, content: words.repeat(bytes > 1e6 ? 120 : 10) },
      ]),
      line(id, cwd, 'assistant', [{ type: 'text', text: `Harbour ${n}: ${words.repeat(12)}` }]),
    ].map((each) => JSON.stringify(each));
    lines.push(...turn);
    size += turn.join('').length;
  }
  return `${lines.join('\n')}\n`;
}

function seed() {
  const cwd = file('proj');
  mkdirSync(cwd, { recursive: true });
  const git = (...args) =>
    execFileSync(
      'git',
      ['-c', 'user.name=Pebble', '-c', 'user.email=pebble@example.invalid', ...args],
      { cwd },
    );
  git('init', '-qb', 'main');
  writeFileSync(join(cwd, 'mesa.yaml'), 'name: tide\n');
  for (let n = 0; n < 12; n++) writeFileSync(join(cwd, `harbour-${n}.md`), words.repeat(20));
  // The largest picture the phone is sent (changes.rs IMAGE_BYTES), its bytes past the header noise.
  const png = Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    randomBytes(400 * 1024 - 8),
  ]);
  writeFileSync(join(cwd, 'chart.png'), png);
  git('add', '.');
  git('commit', '-qm', 'Tide tables');
  git('checkout', '-qb', 'tides');
  for (let n = 0; n < 12; n++) appendFileSync(join(cwd, `harbour-${n}.md`), `\n${words}\n`);
  mesa('register', cwd);
  // The windows and a later run use this copy, so they outlive the checkout.
  copyFileSync(process.argv[1], file('mac-side.mjs'));
  const seeded = { cwd };
  for (const [name, bytes] of [
    ['short', 1],
    ['long', 7e6],
  ]) {
    const quote = (s) => `'${s.replaceAll("'", "'\\''")}'`;
    const vars = `MESA_PROFILE=${profile} MEASURE_DIR=${quote(dir)}`;
    const run = `exec env ${vars} node ${quote(file('mac-side.mjs'))} agent ${name}`;
    const { id } = mesa('open', 'tide', '--terminal', '--run', run);
    const agentSessionId = randomUUID();
    const folder = join(homedir(), '.claude', 'projects', cwd.replaceAll(/[^A-Za-z0-9]/g, '-'));
    mkdirSync(folder, { recursive: true });
    const log = join(folder, `${agentSessionId}.jsonl`);
    writeFileSync(log, transcript(agentSessionId, cwd, bytes));
    // The window is a plain terminal's; the record says Claude Code, so the phone reads a chat.
    const at = join(sessions, `${id}.json`);
    const record = {
      ...JSON.parse(readFileSync(at, 'utf8')),
      kind: 'interactive',
      agent: 'claude',
    };
    const state = { state: 'idle', confidence: 0.95, at: new Date().toISOString(), source: 'mesa' };
    writeFileSync(
      at,
      JSON.stringify({ ...record, name: `Tide docs, ${name}`, agentSessionId, lastState: state }),
    );
    seeded[name] = { id, agentSessionId, log };
  }
  const like = JSON.parse(readFileSync(join(sessions, `${seeded.short.id}.json`), 'utf8'));
  for (let n = 0; n < 28; n++) {
    const id = `tide${String(n).padStart(4, '0')}`;
    const tmux = { ...like.tmux, window: `gone-${n}` };
    const record = { ...like, id, name: `Chart harbour ${n}`, agentSessionId: randomUUID(), tmux };
    writeFileSync(join(sessions, `${id}.json`), JSON.stringify(record));
  }
  writeFileSync(file('seed.json'), JSON.stringify(seeded));
}

const PROMPT = `Bash command

   cat tides/1.txt
   Read a tide table

Do you want to proceed?
❯ 1. Yes
  2. No

Esc to cancel`;

/** What the live windows run; the short one's takes `<land|board|dead> <mark> <session>`, one a line. */
function agent(shown) {
  const seeded = (name) => JSON.parse(readFileSync(file('seed.json'), 'utf8'))[name];
  const hook = (event, name, payload = {}) => {
    const { id, agentSessionId } = seeded(name);
    const at = new Date().toISOString();
    mkdirSync(join(sessions, 'events'), { recursive: true });
    const said = { at, agent: 'claude', event, mesaSessionId: id, agentSessionId, payload };
    appendFileSync(join(sessions, 'events', `${id}.jsonl`), `${JSON.stringify(said)}\n`);
  };
  const act = {
    /** A reply lands as Claude Code writes one: the transcript line, then its Stop hook event. */
    land(mark, name) {
      const mine = seeded(name);
      const text = [{ type: 'text', text: mark }];
      const reply = line(mine.agentSessionId, seeded('cwd'), 'assistant', text);
      note({ kind: 'land', mark });
      appendFileSync(mine.log, `${JSON.stringify(reply)}\n`);
      hook('Stop', name);
    },
    /** The session starts to work, which moves its row on the board, and is idle again later. */
    board(mark, name) {
      note({ kind: 'board', mark });
      hook('UserPromptSubmit', name);
      setTimeout(() => hook('Stop', name), 8000);
    },
    dead: () => writeFileSync(file('dead'), ''),
  };
  if (shown === 'long') {
    process.stdout.write(PROMPT);
    const asked = { tool_name: 'Bash', tool_input: { command: 'cat tides/1.txt' } };
    // Once `seed` has written which session this is.
    setTimeout(() => hook('PermissionRequest', 'long', asked), 10_000);
  }
  createInterface({ input: process.stdin }).on('line', (text) => {
    const [, what, mark, name] = text.match(/(land|board|dead) (\S+) (short|long)/) ?? [];
    // The answer to the send that brought the line goes out first.
    if (what) setTimeout(() => act[what](mark, name), 1500);
  });
}

/** Calls `on(text)` for each whole WebSocket frame of the bytes fed to it, unmasked. */
function frames(on) {
  let held = Buffer.alloc(0);
  return (chunk) => {
    held = Buffer.concat([held, chunk]);
    while (held.length >= 2) {
      const masked = held[1] & 0x80;
      let size = held[1] & 0x7f;
      let at = 2;
      if (size === 126) {
        if (held.length < 4) return;
        size = held.readUInt16BE(2);
        at = 4;
      } else if (size === 127) {
        if (held.length < 10) return;
        size = Number(held.readBigUInt64BE(2));
        at = 10;
      }
      const start = at + (masked ? 4 : 0);
      if (held.length < start + size) return;
      const data = Buffer.from(held.subarray(start, start + size));
      if (masked) for (let n = 0; n < size; n++) data[n] ^= held[at + (n % 4)];
      if ((held[0] & 0x0f) === 1) on(data.toString());
      held = held.subarray(start + size);
    }
  };
}

function tap() {
  const pairs = new Set();
  const seen = (way) => (text) => {
    const { t, id, at, upTo, box } = JSON.parse(text);
    note({ kind: 'frame', way, frame: t, id, at, upTo, size: box?.length });
  };
  const server = createServer(async (request, response) => {
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    const { host: _, connection: __, ...headers } = request.headers;
    const body = chunks.length ? Buffer.concat(chunks) : undefined;
    const url = new URL(request.url, broker);
    if (url.origin !== broker.origin) {
      response.writeHead(400).end();
      return;
    }
    const answer = await fetch(url, {
      method: request.method,
      headers,
      body,
      redirect: 'error',
    }).catch(() => undefined);
    note({ kind: 'http', method: request.method, status: answer?.status });
    response.writeHead(answer?.status ?? 502, { 'content-type': 'application/json' });
    response.end(answer && Buffer.from(await answer.arrayBuffer()));
  });
  server.on('upgrade', (request, mac, head) => {
    const far = connect({ host: broker.hostname, port: 443, servername: broker.hostname });
    const pair = { dead: false };
    pairs.add(pair);
    note({ kind: 'dial' });
    const lines = Object.entries({ ...request.headers, host: broker.host });
    far.write(
      `GET ${request.url} HTTP/1.1\r\n${lines.map((l) => l.join(': ')).join('\r\n')}\r\n\r\n`,
    );
    const [up, down] = [frames(seen('out')), frames(seen('in'))];
    if (head.length) far.write(head);
    mac.setNoDelay(true);
    far.setNoDelay(true);
    mac.on('data', (chunk) => {
      if (pair.dead) return;
      up(chunk);
      far.write(chunk);
    });
    let opening = Buffer.alloc(0);
    far.on('data', (chunk) => {
      if (pair.dead) return;
      mac.write(chunk);
      if (!opening) return down(chunk);
      opening = Buffer.concat([opening, chunk]);
      const end = opening.indexOf('\r\n\r\n');
      if (end < 0) return;
      const rest = opening.subarray(end + 4);
      opening = undefined;
      if (rest.length) down(rest);
    });
    const done = (other) => () => {
      pairs.delete(pair);
      if (!pair.dead) other.destroy();
    };
    mac.on('close', () => {
      note({ kind: 'closed' });
      pairs.delete(pair);
      far.destroy();
    });
    far.on('close', done(mac));
    for (const socket of [mac, far]) socket.on('error', () => {});
  });
  // A line gone with no close: both ends stay open here, and no byte passes any more.
  setInterval(() => {
    if (!existsSync(file('dead'))) return;
    rmSync(file('dead'));
    for (const pair of pairs) pair.dead = true;
    note({ kind: 'dead' });
  }, 100);
  return new Promise((ready) => server.listen(port, '127.0.0.1', ready));
}

const [mode, name] = process.argv.slice(2);
if (mode === 'seed') {
  if (existsSync(file('seed.json')) || existsSync(file('proj')) || existsSync(sessions))
    throw new Error('seed needs a fresh measurement folder and a new profile');
  seed();
} else if (mode === 'agent') agent(name);
else if (mode === 'tap') {
  await tap();
  console.log(`the tap is at http://127.0.0.1:${port}; leave it open, Ctrl-C stops it`);
} else {
  console.error('usage: seed | tap');
  process.exit(2);
}
