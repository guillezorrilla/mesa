/**
 * A share's link (ADR-0041), the page's or the app's: the share's id, then its key after the `#`.
 * Links come from anywhere, so one with any other part (a host, a port, a query) is no link.
 */
const LINK = /^(https:\/\/mesa-hq\.pages\.dev\/s\/|mesa:\/\/share\/)[\w-]{22}#[\w-]{43}$/;

/** Whether `text` is a whole share link; the CLI checks it again before it reads one. */
export const isShareLink = (text: string): boolean => LINK.test(text);

/** Whether `url` is a share link macOS opens Mesa with. */
export const isAppShareLink = (url: string): boolean => url.startsWith('mesa:') && isShareLink(url);

/** What `mesa share read --summary` prints: another person's words, each cut to one line. */
export type SharedSummary = {
  title: string | null;
  project: string | null;
  agent: string | null;
  model: string | null;
  turns: number;
  /** Older turns the share leaves out. */
  older: number;
  files: { path: string | null; added: number; removed: number }[];
  /** It has a diff to apply. */
  patch: boolean;
};
