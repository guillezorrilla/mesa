import type { ServerLogEntry } from './parse.js';

/** An entry of a request, and the source (its id) it was read from. */
export type RequestEntry = ServerLogEntry & { source: string };

export type RequestLines = {
  id: string;
  /** The sources read. */
  sources: string[];
  /** The entries naming the request, oldest first. */
  entries: RequestEntry[];
  /** The sources with older lines than the 2000 entries searched, which may name it too. */
  truncated: string[];
  /** The sources that could not be read, and why: a container gone, a file removed. */
  failed: { source: string; message: string }[];
};
