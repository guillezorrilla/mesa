const PATH = String.raw`(?:~?\/|\.{1,2}\/)?(?:[\w.@+[\]-]+\/)*[\w.@+[\]-]*\.[A-Za-z][\w+-]*(?::\d+(?::\d+)?)?`;
const WHOLE = new RegExp(`^${PATH}$`);
/** Each file a text names. */
export const PATHS = new RegExp(`(?<=^|\\s)(${PATH})(?=$|[\\s,;])`, 'g');

/** Whether `text` reads as a file, with or without its line. */
export const isPath = (text: string) => WHOLE.test(text);

/** Explicit relative citations may also point to extensionless files like Makefile. */
export const isFileLink = (href: string) => isPath(href) || /^\.\/[\w+-]+:\d+(?::\d+)?$/.test(href);
