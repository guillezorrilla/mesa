import type { SessionRecord } from '@mesa/core';

type Checked = SessionRecord['checked'] | null;

/** Whether a monitor check did not do its work: it failed, or a source could not be read. */
export const inTrouble = (checked: Checked) => Boolean(checked?.failed || checked?.blocked);

/** How a monitor check went, in one line; undefined when it recorded nothing. */
export const checkWords = (checked: Checked) => {
  if (!checked) return undefined;
  if (checked.failed) return `Failed: ${checked.text}`;
  if (checked.blocked) {
    const unread = `Could not read ${checked.blocked}`;
    return checked.found ? `${checked.text} ${unread}` : unread;
  }
  return checked.text;
};
