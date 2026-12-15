// ADR-0019's paired-workflow gate (#465, the owner's 2026-10-03 revision): the same invented coding
// tasks run with a model's automatic advice and without it, and assistance passes only if it
// solves at least as many and is no more than 10% slower per solved task, and better on one of
// the two. Faster answers or more decision calls alone never count.

/** The gate, frozen before any paired run. */
export const PAIRED_GATE = {
  /** At least this many distinct tasks, each run this many times in every arm. */
  tasks: 6,
  repetitions: 2,
  /** Time per successful task with assistance may be at most this share worse. */
  slower: 0.1,
  /** An improvement: at least this many more successes, or this share less time per success. */
  moreSuccesses: 1,
  faster: 0.1,
} as const;

/**
 * An arm's totals. Time per successful task is the arm's total wall time over its successes:
 * null, unbounded, when none succeeded.
 */
export type PairedArm = {
  runs: number;
  successes: number;
  wallMs: number;
  msPerSuccess: number | null;
};

/** An arm's counts with its time per successful task. */
export const armTotals = (arm: Omit<PairedArm, 'msPerSuccess'>): PairedArm => ({
  ...arm,
  msPerSuccess: arm.successes ? arm.wallMs / arm.successes : null,
});

/**
 * Arm `on` (assistance) against `off` by the gate's comparisons, the runs already complete: success
 * not lower, time per success at most 10% worse (an unbounded time is worse than any bounded one,
 * and equal to another unbounded one), and at least one improvement. `reason` is the first that
 * fails. A measured result kept without its runs (`measured.ts`) is read this way.
 */
export function armsVerdict(on: PairedArm, off: PairedArm) {
  const time = (a: PairedArm) => a.msPerSuccess ?? Number.POSITIVE_INFINITY;
  const checks = {
    successNotLower: on.successes >= off.successes,
    timeNotWorse: time(on) <= time(off) * (1 + PAIRED_GATE.slower),
    moreSuccesses: on.successes >= off.successes + PAIRED_GATE.moreSuccesses,
    faster: on.msPerSuccess !== null && time(on) <= time(off) * (1 - PAIRED_GATE.faster),
  };
  const reason = !checks.successNotLower
    ? `fewer successes (${on.successes} against ${off.successes})`
    : !checks.timeNotWorse
      ? 'time per successful task more than 10% worse'
      : !(checks.moreSuccesses || checks.faster)
        ? 'no improvement: neither +1 success nor 10% less time per successful task'
        : undefined;
  return { pass: reason === undefined, reason: reason ?? 'passed', checks };
}
