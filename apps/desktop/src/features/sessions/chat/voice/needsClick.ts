/** The longest answer, in words, that may be nothing but a yes. */
const SHORT = 4;
const YES =
  /^(?:yes|yeah|yep|yup|ok|okay|sure|go ahead|do it|approved?|confirm(?:ed)?|accept|allow|please do|sí|si|dale|claro|oui|ja|sim)(?![\p{L}\p{N}])/iu;

/**
 * Whether `said` may be a yes to something `reply` asks, which only a click may give: a word misheard
 * must not approve. Any short answer to a question counts, in every language.
 * shortcut: a long yes is only known in a few languages; add a word when one is missed.
 */
export function needsClick(said: string, reply: string | undefined) {
  if (!reply || !/[?？؟]/.test(reply)) return false;
  const text = said.trim();
  return text.split(/\s+/).length <= SHORT || YES.test(text);
}
