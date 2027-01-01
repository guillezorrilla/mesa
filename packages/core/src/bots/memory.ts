// What `mesa bots memory` prints (rust/mesa-core/src/bots/memory/view.rs).

/** One line of a bot's memory, in its parts. */
export type MemoryLine = {
  /** The whole line as the note has it, which an edit or a removal names it by. */
  line: string;
  text: string;
  /** None for a line a person wrote without. */
  date?: string;
  /** The indented lines under it. */
  more?: string;
};

/** What left the memory in a change: `to` is the line in its place, or the one that replaced it. */
export type MemoryTook = {
  text: string;
  how: 'edited' | 'removed' | 'merged' | 'replaced' | 'moved';
  after?: string;
  to?: string;
};

export type MemoryChange = {
  id: string;
  at: string;
  how: 'added' | 'edited' | 'removed' | 'tidied';
  by: 'person' | 'bot' | 'upkeep';
  took: MemoryTook[];
  gave: string[];
  undone?: string;
  /** Of a tidy-up: how many lines were new to it, and what became of those it took. */
  summary?: { learned: number; replaced: number; merged: number; moved: number };
};

export type MemoryEvery = 'off' | 'nightly' | 'weekly';

export type BotMemory = {
  bot: string;
  /** Its vault note. */
  note: string;
  /** Oldest first; one that does not fit is left out of what its next session starts with. */
  lines: (MemoryLine & { number: number; fits: boolean })[];
  leftOut: number;
  /** The note of what tidy-ups took out, once there is one. */
  archive: string | null;
  archived: (MemoryLine & { became: string })[];
  /** Newest first. */
  changes: MemoryChange[];
  upkeep: {
    every: MemoryEvery;
    next: string | null;
    last: {
      at: string;
      outcome: 'tidied' | 'nothing' | 'skipped' | 'failed';
      /** Why it was skipped (`paused`, `busy`, `budget`, `unchanged`) or failed. */
      reason?: string;
      change?: string;
    } | null;
  };
};
