import type { TextRange } from '@mesa/core';

/** The parts of `ranges` between `start` and `end`, counted from `start`. */
export const rangesWithin = (ranges: readonly TextRange[], start: number, end = Infinity) =>
  ranges
    .filter(([from, to]) => to > start && from < end)
    .map(([from, to]): TextRange => [Math.max(from, start) - start, Math.min(to, end) - start]);
