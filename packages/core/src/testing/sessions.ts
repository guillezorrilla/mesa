import type { SessionRow } from '../sessions/board/rows.js';
import type { NewSession } from '../sessions/record/record.js';

/** A session record before its id: claude working on lantern-cove unless `overrides` say otherwise. */
export function newSession(overrides: Partial<NewSession> = {}): NewSession {
  const project = overrides.project ?? 'lantern-cove';
  const startedAt = overrides.startedAt ?? '2026-09-24T12:00:00.000Z';
  return {
    kind: 'interactive',
    project,
    agent: 'claude',
    tmux: { socket: 'mesa-default', session: project, window: 'claude-aaaaaa' },
    startedAt,
    lastState: { state: 'working', confidence: 0.95, at: startedAt, source: 'mesa' },
    ...overrides,
  };
}

/**
 * A session record across two projects (mesa open --with): lantern-cove, with tide-pool as its
 * additional project, each in its worktree on `feature` under /w, unless `overrides` say otherwise.
 */
export function multiProjectSession(overrides: Partial<NewSession> = {}): NewSession {
  const at = (project: string) => ({ path: `/w/${project}/feature`, branch: 'feature' });
  return newSession({
    worktree: at('lantern-cove'),
    additional: [{ project: 'tide-pool', worktree: at('tide-pool') }],
    ...overrides,
  });
}

/** A board row holding only the fields a test reads. */
export const sessionRow = (fields: object) => fields as SessionRow;
