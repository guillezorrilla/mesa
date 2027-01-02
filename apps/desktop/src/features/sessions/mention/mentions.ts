/** What follows the `@` being typed before the caret, or undefined when none is. */
export const mentionQuery = (text: string, caret: number) =>
  /(?:^|\s)@([^\s@]*)$/.exec(text.slice(0, caret))?.[1];

/** `text` with the mention before `caret` completed as `name`, and where the caret goes. */
export function complete(text: string, caret: number, name: string) {
  const start = caret - (mentionQuery(text, caret)?.length ?? 0);
  const rest = text.slice(caret);
  const before = `${text.slice(0, start)}${name}`;
  return { text: `${before}${/^\s/.test(rest) ? '' : ' '}${rest}`, caret: before.length + 1 };
}
