import type { Mark } from '../decisions/log.js';

// Impact for one profile (`mesa impact`, the Impact screen): the Decision log, the vault's receipts
// and the session records of the last `days` days, for the profile, one project or one session.

/** What `mesa impact mark` did: the Moment and its mark now, null when cleared. */
export type Marked = { moment: string; mark: Mark | null; lesson?: string };
