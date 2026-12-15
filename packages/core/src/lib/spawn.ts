import type { Env } from './process.js';

/** How a process ended; `code` is none when it never started or was killed. */
export type SpawnExit = { code: number | undefined; detail?: string };

/** A running child process, read line by line; the streaming sibling of `Runner`. */
export interface SpawnedProcess {
  /** Writes `text` to the process's stdin. */
  write(text: string): void;
  /** Called with each chunk of stdout, which may end mid-line. */
  onStdout(listener: (chunk: string) => void): void;
  /** Called once when the process ends. */
  onExit(listener: (exit: SpawnExit) => void): void;
  kill(): void;
}

/** Starts a long-lived binary and never throws; a missing binary shows as an exit. */
export type Spawner = (
  file: string,
  args: string[],
  options: { cwd?: string; env?: Env },
) => SpawnedProcess;
