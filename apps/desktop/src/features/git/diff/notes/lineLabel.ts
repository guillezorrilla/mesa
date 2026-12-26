import type { LineRef } from '../lines/lineRef';

/** The lines a note is on, as people read them: `Line 3`, `Lines 3-5`, `Line 3 (old)`. */
export const lineLabel = (first: number, last: number, side?: LineRef['side']) =>
  `${last > first ? `Lines ${first}-${last}` : `Line ${last}`}${side === 'old' ? ' (old)' : ''}`;
