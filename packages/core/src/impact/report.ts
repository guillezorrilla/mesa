import type { DecisionLine, Mark } from '../decisions/log.js';
import { counted } from '../lib/format.js';

// Impact (CONTEXT.md): what Mesa decided and kept for a person, as Moments per session, from the
// Decision log and the vault's receipts. Outcomes are facts read afterwards, never estimates. Pure:
// impact/service.ts gathers what it reads.

/** What happened after a Moment, when Mesa can tell. */
export type Outcome =
  | {
      kind:
        | 'hook-agreed'
        | 'hook-disagreed'
        | 'overridden'
        | 'not-overridden'
        | 'opened'
        | 'not-opened';
      text: string;
    }
  | { kind: 'answered'; minutes: number; text: string };

/** One thing Mesa did for a session that changed something (CONTEXT.md, Moment). */
export type Moment = {
  id: string;
  at: string;
  site: DecisionLine['site'] | 'vault';
  /** The question in plain words. */
  question: string;
  /** What Mesa did, in a few words. */
  title: string;
  by: DecisionLine['by'];
  /** The probability of the answer that stood, when one was given. */
  confidence?: number;
  /** What the rules alone would have said, when it differs. */
  rulesAlone?: string;
  /** The vault notes it brought in or kept. */
  notes?: string[];
  /** Relevance: how many prompts brought the same note in, when more than one. */
  promptCount?: number;
  outcome: Outcome | null;
  /** Only corrections leave the summary. */
  marked?: Mark;
  lessonProject?: string;
  lesson?: string;
  replaces?: string;
};

/** The log lines of a session that changed nothing: one quiet count each. */
export type Folded = {
  agreed: number;
  unsure: number;
  failed: number;
  skipped: number;
  /** Prompts whose note the session already had, so no advice was sent again. */
  repeated: number;
};

export type SessionImpact = {
  /** The Mesa session; null for guarded actions outside one (a push from the Git tab). */
  id: string | null;
  name: string;
  project: string | null;
  /** Oldest first: the session's thread. */
  moments: Moment[];
  folded: Folded;
  /** The model whose agreements `folded` counts, when one was asked. */
  model?: DecisionLine['by'];
};

export type ImpactSummary = {
  /** Sessions the model saw waiting on the person when the rules did not. */
  caught: number;
  /** Other session states the model corrected. */
  corrected: number;
  notesIn: number;
  /** Turns that called work done without evidence, continued to show it. */
  checked: number;
  stopped: number;
  kept: number;
  /** Sessions with at least one Moment. */
  sessions: number;
};

export type ImpactReport = {
  days: number;
  since: string;
  project?: string;
  session?: string;
  summary: ImpactSummary;
  /** The summary as one sentence, or the empty state's words. */
  sentence: string;
  /** Newest activity first. */
  sessions: SessionImpact[];
  lessons?: {
    source: string;
    project: string;
    when: string;
    lesson: string;
    unavailable?: boolean;
  }[];
  failures?: {
    id: string;
    project: string;
    operation: string;
    reason: string;
    count: number;
    fixUnavailable?: true;
    fix?: string;
    remembered?: string;
  }[];
};

/** Who answered, in a person's words. */
export const DECIDERS: Record<DecisionLine['by'], string> = {
  rules: 'Rules',
  jev: 'Jev',
  clef: 'CLEF',
};

/** Who answered a Moment, and how sure, as a row shows it. */
export const answeredBy = (m: Moment) =>
  `${DECIDERS[m.by]}${m.confidence === undefined ? '' : ` ${Math.round(m.confidence * 100)}%`}`;

/** The folded line under a session's thread, or none when nothing folded. */
export function foldedText(session: SessionImpact): string | undefined {
  const { agreed, unsure, failed, skipped, repeated } = session.folded;
  const model = session.model ? DECIDERS[session.model] : 'the model';
  const parts = [
    agreed && `${counted(agreed, 'check')} where ${model} agreed with the rules`,
    unsure && `${unsure} unsure`,
    failed && `${failed} with no answer`,
    skipped && `${counted(skipped, 'prompt')} with no matching note`,
    repeated && `${counted(repeated, 'prompt')} whose note it already had`,
  ].filter((p): p is string => Boolean(p));
  return parts.length ? `+ ${parts.join(', ')}` : undefined;
}
