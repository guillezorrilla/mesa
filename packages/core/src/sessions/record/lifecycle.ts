import type { ManagedRow, SessionRow } from '../board/rows.js';
import { GENERAL_PROJECT } from './general.js';
import type { SessionRecord } from './record.js';
import { FINAL_STATES, WAITING_STATES } from './states.js';

// Where a session is in its life (CONTEXT.md, Session): over, exited, queued, active, waiting,
// resumable, recoverable, interrupted, and whether its transcript is read (reviewable). Pure, importing
// only pure modules, so the app bundles it (`@mesa/core/browser`).

/** Its agent is through: stopped, or seen done or failed. A queue waits for this (CONTEXT.md, Queued session). */
export const isOver = (r: Pick<SessionRecord, 'endedAt' | 'lastState'>) =>
  Boolean(r.endedAt) || FINAL_STATES.has(r.lastState.state);

/** Its agent has exited: stopped, its window gone, or its pane dead (done or failed). */
export const exited = (s: SessionRow) =>
  !asleep(s) && (!s.alive || FINAL_STATES.has(s.lastState.state));
/** Whether the app shows the session a prompt field: an agent still running, not a run or a terminal. */
export const takesPrompt = (s: SessionRow) =>
  !exited(s) && (!s.managed || s.kind === 'interactive');
/** A Mesa session put to sleep: no agent runs, but it has not exited (CONTEXT.md, Sleeping session). */
export const asleep = (s: SessionRow) => s.managed && Boolean(s.sleeping) && !s.endedAt;
/** A Mesa session Stop ends or cancels: running, queued, or asleep. */
export const stoppable = (s: SessionRow) => s.alive || queued(s) || asleep(s);
/** Mid-turn: its agent works, or waits on a person to answer, so its checkout may still change. */
export const inTurn = (s: Pick<SessionRecord, 'lastState'>) =>
  s.lastState.state === 'working' || WAITING_STATES.has(s.lastState.state);
/** A session Mesa may type into: a live agent, or a sleeping one, which a send wakes first. */
export const sendable = (s: SessionRow): s is ManagedRow =>
  liveAgent(s) || (reviewable(s) && asleep(s));
/** A Mesa session waiting to start (mesa open --after): a Stop cancels it. */
export const queued = (s: SessionRow) => s.managed && s.lastState.state === 'queued';
/** A running or queued Mesa session shown in the sidebar. */
export const activeSession = (s: SessionRow) => s.managed && (!exited(s) || queued(s));
/** A session in the sidebar that waits for input: what the visual alert counts. */
export const waitingForInput = (s: SessionRow) =>
  activeSession(s) && WAITING_STATES.has(s.lastState.state);
/**
 * A Mesa session with an interactive agent, whose transcript Chat and Message actions read; a plain
 * terminal shows only itself.
 */
export const reviewable = (s: SessionRow): s is ManagedRow =>
  s.managed && s.kind === 'interactive' && s.agent !== 'terminal';
/**
 * A live agent session in a window: one that switches Structured and Terminal
 * (ADR-0029), unless core says its Chat reads the transcript (`chat`).
 */
export const switchable = (s: SessionRow): s is ManagedRow =>
  liveAgent(s) && !s.background && s.chat !== 'transcript';
/** A live Mesa session with an interactive agent: one Mesa can type a prompt into. */
export const liveAgent = (s: SessionRow): s is ManagedRow => reviewable(s) && s.alive && !s.endedAt;
/**
 * Whether an image can go to its agent with a prompt: Mesa's host hands it over, and Claude Code
 * reads one by its path in its own terminal too. Codex's and Antigravity's terminals take none.
 */
export const takesImage = (s: SessionRow) =>
  s.managed && (s.agent === 'claude' || s.view === 'structured');
/** A Mesa session in a registered project, whose checkout the Diff panel compares with its base. */
export const diffable = (s: SessionRow): s is ManagedRow =>
  s.managed && s.project !== GENERAL_PROJECT;
/** A Mesa session whose agent has exited and whose conversation can reopen. */
export const resumable = (s: SessionRow) =>
  s.managed && exited(s) && Boolean(s.agentSessionId || s.resumeEmpty) && !s.resumedBy;
/** A saved run with no usable terminal that has not been explicitly ended or hidden. */
export const recoverable = (s: SessionRow): s is ManagedRow =>
  s.managed &&
  exited(s) &&
  !s.backgroundId &&
  !s.endedAt &&
  !s.archivedAt &&
  !s.resumedBy &&
  !queued(s);
