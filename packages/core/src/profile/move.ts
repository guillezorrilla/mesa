/** One thing a move of projects is about, as `mesa profile move` names it: `note:wiki/tides.md`. */
export type MoveUnit = { key: string; kind: string; id: string; title: string };
export type MoveReason = MoveUnit & { why: string };

/** What `mesa profile move` does or did (ADR-0047); with `--dry-run` nothing is copied. */
export type MovePlan = {
  from: string;
  to: {
    profile: string;
    vault: string;
    /** The profile is made too. */
    new: boolean;
    /** Why `vault` is one to be made; null when the profile has a vault of its own. */
    vaultFor: 'new' | 'missing' | 'shared' | null;
    /** The profile that uses its vault now, for `shared`. */
    sharesWith: string | null;
  };
  projects: string[];
  wholeVault: boolean;
  /** `there`: the target has the same already. */
  goes: (MoveUnit & { there: boolean })[];
  /** The person's to decide: it stays unless `--take` names it. */
  asks: MoveReason[];
  stays: MoveReason[];
  running: MoveUnit[];
  clashes: MoveReason[];
  /** What to sign in to again. */
  connect: string[];
  company: {
    /** Where the target's Audit log goes. */
    sends: string | null;
    refused: { key: string; why: string }[];
    locked: { project: string; keys: string[] }[];
  };
  notes: string[];
  move: string | null;
  copied: boolean;
};

/** A move made from this profile (`mesa profile moves`). */
export type ProjectMove = {
  id: string;
  to: string;
  at: string;
  projects: string[];
  state: 'copying' | 'copied' | 'finished' | 'undone';
  wholeVault: boolean;
  /** What the person took along, by `MoveUnit.key`. */
  take: string[];
  /** What the last finish or undo could not remove. */
  left: { how: 'finish' | 'undo'; stays: MoveEnd['stays'] } | null;
};

/** What finishing or undoing a move removed, and what it left. */
export type MoveEnd = {
  move: string;
  removed: number;
  stays: { key: string; title: string; why: string }[];
};
