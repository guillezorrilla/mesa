// Written by Mesa for each Claude Code Terminal (rust/mesa-core/src/hooks/person.rs). A message the
// person sent is submitted as their own words. It never touches the input box, and what Claude Code
// refuses goes back to Mesa, whose own hook delivers it.
import type { Hook, Register } from 'claude-code';

const EVERY_MS = 250;
/** Looks left out after one that failed, so a Mesa that cannot answer is asked once a second. */
const REST = 4;

const start: Hook<'session.start'> = async ($, e, next) => {
  const started = await next(e);
  // Mesa writes this file when a message waits.
  const signal = await $.env.get('MESA_CLAUDE_MOD');
  if (!signal) return started;
  let seen = 0;
  let busy = false;
  let rest = 0;
  // What became of words Mesa gave, until it knows.
  const told: { ids: string[]; sent: boolean }[] = [];
  const mesa = async (event: string, more = {}) => {
    const payload = { hook_event_name: event, session_id: await $.session.id(), ...more };
    const ran = await $.process.run(['mesa', 'hook', 'claude', '--continues'], {
      stdin: JSON.stringify(payload),
    });
    if (ran.exitCode !== 0) throw new Error(`mesa hook: ${ran.stderr}`);
    return ran.stdout.trim();
  };
  const look = async () => {
    for (let given = told[0]; given; given = told[0]) {
      await mesa('PersonGiven', given);
      told.shift();
    }
    const { mtimeMs } = await $.fs.stat(signal);
    if (mtimeMs === seen) return;
    for (let said = await mesa('PersonTake'); said; said = await mesa('PersonTake')) {
      const { ids, text } = JSON.parse(said);
      // It resolves once the words are in a turn, which a long tool call can hold back.
      void $.prompt.submit({ text, asUser: true, wait: false }).then(
        (got) => told.push({ ids, sent: !('drop' in got) }),
        () => told.push({ ids, sent: false }),
      );
    }
    seen = mtimeMs;
  };
  $.clock.every(EVERY_MS, async () => {
    if (busy || rest-- > 0) return;
    busy = true;
    // What fails is tried again; past a few seconds Mesa's own hook has the words not taken yet.
    rest = await look().then(
      () => 0,
      () => REST,
    );
    busy = false;
  });
  return started;
};

export const register: Register = (on) => {
  on('session.start', start);
};
