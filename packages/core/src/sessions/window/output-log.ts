/** What `mesa logs` prints: a session's output lines, and its log's path, null when it has none. */
export type SessionLog = { session: string; path: string | null; lines: string[] };
