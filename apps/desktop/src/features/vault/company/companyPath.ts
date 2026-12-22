const PREFIX = 'org:';

/** Whether `path` is a note of the company's, as `mesa vault search` marks it. */
export const isCompanyPath = (path: string) => path.startsWith(PREFIX);

/** The path as a person reads it, beside the company's name. */
export const plainPath = (path: string) => (isCompanyPath(path) ? path.slice(PREFIX.length) : path);

/** A note's name: its file's, without the extension. */
export const noteName = (path: string) => plainPath(path).split('/').at(-1)?.replace(/\.md$/, '');
