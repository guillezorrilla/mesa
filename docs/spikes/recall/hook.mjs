// Native UserPromptSubmit. Bind the throwaway session to this conversation only.
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const [agent, home, arm] = process.argv.slice(2);
const input = readFileSync(0, 'utf8');
const event = JSON.parse(input);
if (!event.session_id || event.hook_event_name !== 'UserPromptSubmit') process.exit(1);
const id = 'test1855';
const at = new Date().toISOString();
const session = {
  id, agent, project: 'grain-pier', kind: 'interactive', startedAt: at,
  agentSessionId: event.session_id, goal: event.prompt, events: [],
  tmux: { socket: 'unused', session: 'unused', window: '@1' },
  lastState: { state: 'idle', confidence: 1, at, source: 'hook' },
};
writeFileSync(`${home}/.mesa/default/sessions/${id}.json`, JSON.stringify(session), { flag: 'wx' });
const mesa = resolve(import.meta.dirname, '../../../rust/target/debug/mesa');
const start = performance.now();
const result = spawnSync(mesa, ['hook', agent, '--continues'], {
  input, encoding: 'utf8', timeout: 3000,
  env: { PATH: '/usr/bin:/bin', HOME: home, MESA_PROFILE: 'default',
    MESA_TEST_BIN: home + '/bin', MESA_TEST_NEIGHBOR: 'system', MESA_SESSION_ID: id, MESA_TEST_RECALL: arm },
});
const ms = Math.ceil(performance.now() - start);
const words = result.stdout.trim();
writeFileSync(`${home}/measurement`, JSON.stringify({
  ms, status: result.status, prompt: event.prompt, words, stats: result.stderr,
}));
if (words) process.stdout.write(words);
