import type { Bot } from '@mesa/core';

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

/** The bots `text` mentions, each once. */
export function mentioned<T extends Pick<Bot, 'name'>>(text: string, bots: readonly T[]): T[] {
  const names = new Set(
    [...text.matchAll(/(?:^|[\s(,])@([a-z0-9-]+)(?![\w/.]*[\w/])/gi)].map((m) =>
      m[1]?.toLowerCase(),
    ),
  );
  return bots.filter(({ name }) => names.has(name));
}
