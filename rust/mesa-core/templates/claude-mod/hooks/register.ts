// Written by Mesa for each Claude Code Terminal (rust/mesa-core/src/hooks/person.rs). A message the
// person sent is submitted as their own words. It never touches the input box, and what Claude Code
// refuses goes back to Mesa, whose own hook delivers it.
import type { Hook, Register } from 'claude-code';

const EVERY_MS = 250;

const start: Hook<'session.start'> = async ($, e, next) => {
  const started = await next(e);
  // Mesa writes this file when a message waits.
  const signal = await $.env.get('MESA_CLAUDE_MOD');
  if (!signal) return started;
  let seen = 0;
  let busy = false;
  const mesa = async (event: string, more = {}) => {
    const payload = { hook_event_name: event, session_id: await $.session.id(), ...more };
    const ran = await $.process.run(['mesa', 'hook', 'claude', '--continues'], {
      stdin: JSON.stringify(payload),
    });
    return ran.stdout.trim();
  };
  const look = async () => {
    const { mtimeMs } = await $.fs.stat(signal);
    if (mtimeMs === seen) return;
    for (let said = await mesa('PersonTake'); said; said = await mesa('PersonTake')) {
      const { ids, text } = JSON.parse(said);
      // It resolves once the words are in a turn, which a long tool call can hold back.
      const sent = $.prompt.submit({ text, asUser: true, wait: false }).then(
        (got) => !('drop' in got),
        () => false,
      );
      void sent.then((ok) => mesa('PersonGiven', { ids, sent: ok })).catch(() => undefined);
    }
    seen = mtimeMs;
  };
  $.clock.every(EVERY_MS, async () => {
    if (busy) return;
    busy = true;
    // What fails is tried at the next look; past a few seconds Mesa's own hook has it.
    await look().catch(() => undefined);
    busy = false;
  });
  return started;
};

export const register: Register = (on) => {
  on('session.start', start);
};
