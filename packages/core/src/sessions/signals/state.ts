import type { Decision } from '../../decisions/types.js';
import type { SessionRecord } from '../record/record.js';

type LastState = SessionRecord['lastState'];

/**
 * A board row's place: its state, its attention (0 to 1), and the Decision behind them, which a
 * state Mesa holds (queued, stopped) has none of.
 */
export type Placement = { lastState: LastState; attention: number; decision?: Decision };
