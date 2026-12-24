import type { ProjectRow, SessionState, TreeRow } from '@mesa/core';
import {
  activeSession,
  listedSession,
  reportedState,
  sessionProjects,
  WAITING_STATES,
} from '@mesa/core/browser';
import { stateTone } from '@/features/sessions/state/stateTone';

/** How pressing a session's state is, most first: one that waits on the person, then a failed one. */
const RANK: Record<SessionState, number> = {
  'waiting-permission': 0,
  'waiting-question': 0,
  failed: 1,
  working: 2,
  idle: 3,
  queued: 4,
  done: 5,
  stopped: 6,
};

/** A project's most pressing state, a session in it, and how many are, in words ("2 need you"). */
export type ProjectUrgency = { state: SessionState; session: string; line: string };

/**
 * What `project` most needs, from the sessions that work in it, workers and additional projects
 * too; none when it has none. A session whose window went away counts only when it failed: its last
 * state says nothing about now.
 */
export function projectUrgency(
  project: string,
  sessions: readonly TreeRow[],
): ProjectUrgency | undefined {
  const mine = sessions.filter(
    (row) =>
      row.managed &&
      listedSession(row) &&
      sessionProjects(row).includes(project) &&
      (activeSession(row) || reportedState(row) === 'failed'),
  );
  const [first] = [...mine].sort((a, b) => RANK[reportedState(a)] - RANK[reportedState(b)]);
  if (!first) return undefined;
  const state = reportedState(first);
  const count = mine.filter((row) => RANK[reportedState(row)] === RANK[state]).length;
  const words = WAITING_STATES.has(state)
    ? `${count === 1 ? 'needs' : 'need'} you`
    : stateTone(state).label.toLowerCase();
  return { state, session: first.id, line: `${count} ${words}` };
}

/** The projects, the most pressing first; those alike, and those with no session, keep their order. */
export function byUrgency(projects: readonly ProjectRow[], sessions: readonly TreeRow[]) {
  const rank = (urgency?: ProjectUrgency) => (urgency ? RANK[urgency.state] : Number.MAX_VALUE);
  return projects
    .map((project) => ({ project, urgency: projectUrgency(project.name, sessions) }))
    .sort((a, b) => rank(a.urgency) - rank(b.urgency));
}
