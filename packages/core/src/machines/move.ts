import type { MoveEnd, MoveReason, MoveUnit } from '../profile/move.js';

/** What a person can leave out of a move to a machine as a whole. */
export type MachineMovePart = 'vault' | 'settings' | 'sessions';

/** One thing a move to a machine does. */
export type MachineMoveStep = 'vault' | 'session' | 'project' | 'settings' | 'compare';

/** What `mesa machines move` does or did (ADR-0051); with `--dry-run` nothing is copied. */
export type MachineMovePlan = {
  machine: string;
  profile: string;
  projects: string[];
  without: MachineMovePart[];
  /** `own`: the machine has a vault already, so this Mac's stays here; `there`: it was copied before. */
  vault: { state: 'out' | 'goes' | 'there' } | { state: 'own'; at: string };
  /** `there`: the machine has all of it; `to`: the folder there. */
  goes: (MoveUnit & { bytes: number; there: boolean; to?: string })[];
  /** The person's to decide: it stays unless `--take` names it. */
  asks: MoveReason[];
  stays: MoveReason[];
  running: MoveUnit[];
  clashes: MoveReason[];
  /** Goes, and the person should know this of it. */
  careful: { key: string; title: string; why: string }[];
  /** What to sign in to again there. */
  connect: string[];
  notes: string[];
  bytes: number;
  free: number;
  fits: boolean;
  move: string | null;
  /** On a company's Mac: its rules stop there. */
  company?: string;
};

/** A move made to a machine (`mesa machines moves`). */
export type MachineMove = {
  id: string;
  /** The machine's name. */
  to: string;
  at: string;
  projects: string[];
  state: 'copying' | 'copied' | 'undone';
  take: string[];
  without: MachineMovePart[];
  connect: string[];
  /** The person went over to the machine. */
  used: boolean;
  /** Taking it back was cut off, and is to be done again before anything else. */
  undoing?: boolean;
  /** What it does, in the order in which it does it, and how far each is; `stopped` is where it was cut off. */
  steps: { step: MachineMoveStep; state: 'todo' | 'now' | 'done' | 'stopped' }[];
  /** Set while a process copies: the part on its way (a step, or `project:<name>`) and the bytes. */
  progress: { at: string; done: number; all: number } | null;
};

/** What going over to the machine turned on there, and off here. */
export type MachineMoveUse = {
  machine: string;
  bots: string[];
  automations: string[];
  failed: { name: string; why: string }[];
};

/** What taking a move to a machine back removed there; `paused` stays paused on this Mac. */
export type MachineMoveEnd = MoveEnd & { paused: { bots: string[]; automations: string[] } };
