import type { PrRow, PrSession, TreeRow } from '@mesa/core';
import { agentLabel, botLabel, reviewing, reviewsOf, sessionLabel } from '@mesa/core/browser';
import type { PrRef } from '@/lib/client/projects/prs';

/** The board's managed rows, the ones that can be review sessions. */
const managed = (rows: readonly TreeRow[]) => rows.flatMap((row) => (row.managed ? [row] : []));

/** The board's review sessions of `pr`, oldest round first, and the live one, opened not restarted. */
export const reviewSessionsOf = (rows: readonly TreeRow[], pr: PrRef) =>
  reviewsOf(managed(rows), pr.project, pr.number, (row) => row.alive);

/** Who a session is to a person: its bot, else its name, else its agent. */
export const whoIs = (session: PrSession) =>
  session.bot ? botLabel(session.bot) : (session.name ?? agentLabel(session.agent ?? 'claude'));

/**
 * The sessions behind `pr`, newest first, as core gives them; a review started since the pull
 * request was read is on the board before it.
 */
export function sessionsBehind(
  rows: readonly TreeRow[],
  pr: PrRef & { sessions?: PrSession[]; mine?: boolean; turn?: PrRow['turn'] },
): PrSession[] {
  const known = pr.sessions ?? [];
  if (pr.mine || pr.turn === 'mine') return known;
  const started = reviewSessionsOf(rows, pr).all.filter(
    (row) => !known.some(({ id }) => id === row.id),
  );
  return [
    ...started.reverse().map((row) => ({
      id: row.id,
      name: sessionLabel(row),
      agent: row.agent,
      ...(row.bot ? { bot: row.bot } : {}),
      as: 'review' as const,
    })),
    ...known,
  ];
}

/** What a list row says of the newest review of its pull request. */
export type RowReview = {
  /** The bot that did it, else its agent. */
  by: string;
  /** Its round is in progress; an idle agent is through with it. */
  running: boolean;
  /** The session still open, to go back to. */
  live?: string;
};

const doneBy = ({ bot, agent }: Pick<PrSession, 'bot' | 'agent'>) =>
  bot ? botLabel(bot) : agent && agentLabel(agent);

/**
 * The newest review session of `pr`, else the session that left the findings on it, which is through:
 * what it does now may be about anything.
 */
export function rowReview(rows: readonly TreeRow[], pr: PrRow): RowReview | undefined {
  const { all, live } = reviewSessionsOf(rows, pr);
  const last = all.filter(reviewing).at(-1) ?? all.at(-1);
  const left = pr.sessions?.find((session) => session.as === 'review' || session.as === 'findings');
  const by = last ? doneBy(last) : left && doneBy(left);
  if (!by) return undefined;
  return {
    by,
    running: last !== undefined && reviewing(last),
    ...(live ? { live: live.id } : {}),
  };
}
