export type Check = {
  name: string;
  ok: boolean;
  /** How to show the row: `fail` blocks Mesa, `warn` does not. */
  status: 'ok' | 'warn' | 'fail';
  version?: string;
  hint: string;
  path?: string;
  registered?: boolean;
  /** On a missing binary Mesa can install: its Homebrew command (`mesa doctor install`). */
  install?: string;
  /** What `mesa doctor --fix` stops (tmux servers left by deleted profiles). */
  stoppable?: true;
};

/** Decided here once: `healthy` when tmux and at least one agent answered; `summary` says why not. */
export type DoctorReport = {
  healthy: boolean;
  summary: string;
  checks: Check[];
  egress?: Egress[];
};

/** Something Mesa sends off this Mac: where to (`off` for nowhere), and whether the company decides it. */
export type Egress = { what: string; to: string; managed: boolean };
