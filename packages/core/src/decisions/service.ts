import type { AssistMode } from './evaluate.js';
import type { SiteMeasure } from './measured.js';
import type { REQUEST_SITES } from './request.js';
import type { DecisionUse } from './session-decisions.js';
import type { SiteMode } from './site-mode.js';
import type { DecisionsModel } from './types.js';

/** What a session's details show of its decision assistance (`mesa decisions status`). */
export type DecisionStatus = {
  session: string;
  project: string;
  model: DecisionsModel;
  off: boolean;
  sites: {
    site: (typeof REQUEST_SITES)[number];
    mode: SiteMode;
    acceptAt?: number;
    experimental?: true;
    measured?: SiteMeasure;
  }[];
  deadlines: Record<AssistMode, number>;
  packetChars: number;
  ready: number;
  use: DecisionUse[];
};
