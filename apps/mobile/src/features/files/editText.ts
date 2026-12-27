// What the phone's editor does to a file's text beside typing.

/** `text` with `key` in place of what is selected. */
export const withKey = (
  text: string,
  { start, end }: { start: number; end: number },
  key: string,
) => text.slice(0, start) + key + text.slice(end);

/** What Tab types in this file: a tab where its lines start with one, else two spaces. */
export const tabOf = (text: string) => (/^\t/m.test(text) ? '\t' : '  ');

/** `edited` with the line endings of `original`, as a phone's keyboard types only `\n`. */
export const withEndings = (original: string, edited: string) =>
  /\r\n/.test(original) && !/(^|[^\r])\n/.test(original)
    ? edited.replace(/\r?\n/g, '\r\n')
    : edited;
