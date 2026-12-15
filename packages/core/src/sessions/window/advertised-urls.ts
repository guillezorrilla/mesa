// Advertised URLs (CONTEXT.md): the local addresses a session's dev server printed in its window,
// read from its Output log.

export type AdvertisedUrl = {
  session: string;
  sessionName: string;
  url: string;
  host: string;
  port: number;
  /** Whether a process listens on the port now; null when lsof could not tell. */
  listening: boolean | null;
};
