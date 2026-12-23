/** Mesa's line that opens a bot's brief, and a prompt that quotes another session (rust/mesa-core/src/bots/). */
const BRIEF = /^\[mesa\] You are [^\n]+?, a bot:/;
const QUOTES = /^`{3,}untrusted-/m;

/** What a long prompt of Mesa's own is, in one line; undefined for any other, which shows whole. */
export function mesaPrompt(text: string) {
  if (BRIEF.test(text)) return 'Its brief: who it is and how it works';
  if (!text.startsWith('[mesa] ') || !QUOTES.test(text)) return undefined;
  return /^\[mesa\] (.+?[.:])(\s|$)/.exec(text)?.[1] ?? 'A prompt from Mesa';
}
