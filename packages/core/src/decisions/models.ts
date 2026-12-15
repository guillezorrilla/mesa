/**
 * The deadline of a call made beside a turn or a Board read, which no one waits on: the whole
 * turn hook, from its start to its exit, ends within it (ADR-0019, 2026-10-08 amendment: 3,000 ms,
 * raised from 1,500 ms so a slow answer still arrives; well under the agents' own hook limits).
 */
export const PER_TURN_MS = 3_000;
/** The added time a turn's hook should stay within at p95: monitored, not a cutoff (ADR-0019). */
export const TURN_TARGET_P95_MS = 1_500;
