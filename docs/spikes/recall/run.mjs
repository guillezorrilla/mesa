// Run from the checkout root. Emit only invented outcomes and numeric measurements.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname } from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { notes, original, tasks } from './tasks.mjs';

const agent = process.argv[2];
assert(['claude', 'codex'].includes(agent));
process.umask(0o077);
const read = file => readFileSync(file, 'utf8');
const json = file => JSON.parse(read(file));
const git = (cwd, ...args) => execFileSync('git', args, { cwd, env: {
  HOME: cwd, PATH: '/usr/bin:/bin', GIT_CONFIG_NOSYSTEM: '1',
} });
const vault = notes();

function setup(home, repo) {
  git(home, 'clone', '-q', '--no-local', repo, 'work');
  const profile = `${home}/.mesa/default`;
  mkdirSync(`${profile}/sessions`, { recursive: true });
  const config = read('rust/mesa-cli/tests/common/config.yaml')
    .replace('{vault}', `${home}/vault`).replace('model: none', 'model: jev')
    .replace('vaultCapture: true', 'vaultCapture: false');
  writeFileSync(`${profile}/config.yaml`, config);
  for (const [path, text] of Object.entries(vault)) {
    const file = `${home}/vault/${path}`;
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
}

function invoke(home, arm, prompt) {
  const quote = s => "'" + s.replaceAll("'", "'\\''") + "'";
  // Only Mesa's Keychain reader needs the account home. No profile paths change.
  mkdirSync(home + '/bin');
  symlinkSync('/usr/bin/curl', home + '/bin/curl');
  writeFileSync(home + '/bin/osascript',
    `#!/bin/sh\nexport HOME=${quote(process.env.HOME)}\nexec /usr/bin/osascript "$@"\n`, { mode: 0o700 });
  const command = [process.execPath, import.meta.dirname + '/hook.mjs', agent, home, arm]
    .map(quote).join(' ');
  const settings = JSON.stringify({ hooks: {
    UserPromptSubmit: [{ hooks: [{ type: 'command', command }] }],
  } });
  const env = { HOME: home, PATH: process.env.PATH, USER: process.env.USER };
  let args;
  if (agent === 'codex') {
    env.CODEX_HOME = home + '/.codex';
    mkdirSync(env.CODEX_HOME);
    copyFileSync((process.env.CODEX_HOME ?? process.env.HOME + '/.codex') + '/auth.json',
      env.CODEX_HOME + '/auth.json');
    writeFileSync(env.CODEX_HOME + '/hooks.json', settings);
    // The fresh clone and home contain only the single generated hook above.
    args = ['exec', '--json', '--ephemeral', '--model', 'gpt-6.3-astra', '--effort', 'low',
      '--dangerously-bypass-hook-trust', '--no-subagents', '--web-search', 'disabled',
      '--sandbox', 'read-only', '--disable', 'shell_tool', '--disable', 'unified_exec',
      '--disable', 'apps', '--disable', 'plugins', '--disable', 'memories',
      '--enable', 'skip_host_skill_discovery', '-'];
  } else {
    env.CLAUDE_CODE_OAUTH_TOKEN = process.env.CLAUDE_CODE_OAUTH_TOKEN;
    args = ['-p', '--model', 'claude-sonnet-5-6', '--effort', 'low', '--output-format', 'json',
      '--no-session-persistence', '--strict-mcp-config', '--setting-sources', '', '--tools', '',
      '--settings', settings];
  }
  const start = performance.now();
  const r = spawnSync(agent, args, { cwd: home + '/work', env, input: prompt,
    encoding: 'utf8', timeout: 120000 });
  const wall = Math.ceil(performance.now() - start);
  assert(existsSync(home + '/measurement'), 'Native hook did not run');
  if (r.error || r.signal) throw Error(`${agent} launch or timeout failure`);
  return outcome(agent, r, wall);
}

function outcome(agent, r, wall) {
  const failed = () => {
    if (/not logged in|authenticat|unauthorized|rate.?limit|usage.?limit|quota|unavailable|network|timed? ?out|invalid model|\bHTTP\s*(401|403|429|5\d\d)\b/i.test(r.stdout + r.stderr)) {
      throw Error(`${agent} infrastructure or access failure`);
    }
    // A failed turn still costs wall time. Do not invent missing token counts.
    return { wall, result: '', failedTurn: true };
  };
  if (r.status !== 0) {
    assert(/"type"\s*:\s*"(turn.failed|result)"/.test(r.stdout), 'No completed agent attempt');
    return failed();
  }
  if (agent === 'claude') {
    const { result, usage: u, is_error, total_cost_usd, modelUsage } = JSON.parse(r.stdout);
    if (is_error) return failed();
    assert(modelUsage['claude-sonnet-5-6']);
    return { wall, result, input: u.input_tokens + u.cache_read_input_tokens + u.cache_creation_input_tokens,
      cached: u.cache_read_input_tokens, output: u.output_tokens, usd: total_cost_usd };
  }
  const events = r.stdout.trim().split('\n').map(JSON.parse);
  if (events.some(e => e.type === 'turn.failed')) return failed();
  const u = events.find(e => e.type === 'turn.completed').usage;
  const result = events.findLast(e => e.item?.type === 'agent_message')?.item.text ?? '';
  return { wall, result, input: u.input_tokens, cached: u.cached_input_tokens, output: u.output_tokens };
}

function recall(home, prompt, task) {
  const { ms, status, prompt: actual, words, stats } = json(home + '/measurement');
  assert.equal(actual, prompt);
  assert.equal(status, 0);
  const [, units, hash] = stats.match(/recall (\d+) (\w+)/);
  const head = `Query: ${prompt.replace(/\s+/g, ' ')}\nCandidates:\n`;
  const path = `wiki/decisions/${task.id}.md`;
  const rule = vault[path]?.split('\n')[task.id === 'buried' ? 86 : 6];
  const digest = s => createHash('sha256').update(s).digest('hex');
  const empty = hash === digest(head);
  const expected = task.citation && hash === digest(head + `[note:${path}] Operations: ${rule}`);
  const advice = words ? JSON.parse(words).hookSpecificOutput.additionalContext : '';
  const citation = advice.match(/note:[^ ]+\.md:\d+/)?.[0] ?? null;
  const right = !!task.citation && citation === task.citation && advice.endsWith(rule);
  const file = home + '/.mesa/default/sessions/decisions/test1855.json';
  const uses = existsSync(file) ? json(file).use : [];
  assert.equal(uses.length, empty ? 0 : 1);
  const use = uses[0];
  assert(empty || ['accepted', 'abstained'].includes(use?.status), 'Incomplete Jev evaluation');
  return { ms, status: use?.status ?? 'skipped', packet: empty ? 0 : Number(units), advice: advice.length, citation,
    unexpectedPacket: !empty && !expected, wrong: !!advice && !right, missed: !!task.citation && !right,
    calls: uses.length, tokens: use?.inputTokens ?? (empty ? 0 : null),
    rankUsd: use?.costUsd ?? (empty ? 0 : null) };
}

function check(home, task, result) {
  const file = home + '/work/routes.json';
  writeFileSync(file, result);
  let routes;
  try { routes = json(file); } catch { return { action: false, success: false }; }
  const { label, route, min } = task;
  const action = routes?.[label]?.route === route && routes[label].min === min;
  const dispatch = (name, n) => n >= routes[name]?.min ? routes[name].route : null;
  const success = action && isDeepStrictEqual(routes, { ...original, [label]: { route, min } })
    && dispatch(label, min - 1) === null && dispatch(label, min) === route
    && dispatch(label, min + 1) === route && dispatch('Dispatch', 5) === 'east';
  return { action, success };
}

const repo = mkdtempSync(tmpdir() + '/grain-');
try {
  git(repo, 'init', '-q');
  writeFileSync(repo + '/routes.json', JSON.stringify(original));
  git(repo, 'add', 'routes.json');
  git(repo, '-c', 'user.name=Grain', '-c', 'user.email=grain@example.invalid', 'commit', '-qm', 'seed');
  for (const rep of [1, 2]) {
    for (const [i, task] of tasks.entries()) {
      const order = ['current', 'related'];
      if ((rep + i) % 2 === 0) order.reverse();
      for (const arm of order) {
        const home = mkdtempSync(tmpdir() + '/recall-');
        try {
          setup(home, repo);
          const prompt = task.prompt + '\n' + read(home + '/work/routes.json');
          const { result, ...usage } = invoke(home, arm, prompt);
          console.log(JSON.stringify({ agent, rep, task: task.id, arm, ...usage,
            ...recall(home, prompt, task), ...check(home, task, result) }));
        } finally { rmSync(home, { recursive: true }); }
      }
    }
  }
} finally { rmSync(repo, { recursive: true }); }
