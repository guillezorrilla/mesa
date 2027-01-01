/** The longest answer, in words, that may be nothing but a yes. */
const SHORT = 4;
const YES =
  /^(?:yes|yeah|yep|yup|ok|okay|sure|go ahead|do it|approved?|confirm(?:ed)?|accept|allow|please do|sí|sì|dale|claro|oui|ja|sim)(?![\p{L}\p{N}])/iu;

/**
 * Whether `said` may be a yes, which only a click may give: a word misheard must not approve. One that
 * starts with a yes always counts, as a reply can ask without a question mark; after a question any
 * short answer does, in every language.
 * shortcut: a long yes is only known in a few languages; add a word when one is missed.
 */
export function needsClick(said: string, reply: string | undefined) {
  const text = said.trim();
  const asked = /[?？؟]/.test(reply ?? '');
  return YES.test(text) || (asked && text.split(/\s+/).length <= SHORT);
}
