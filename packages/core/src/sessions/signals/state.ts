import { AGENTS } from '../../agents/agents.js';
import type { AgentProcess } from '../../agents/listing.js';
import type { Agent } from '../../agents/names.js';
import type { SystemOneProvider } from '../../decisions/systemone.js';
import type { Decision } from '../../decisions/types.js';
import type { SessionRecord } from '../record/record.js';
import { FINAL_STATES, type SessionState, WAITING_STATES } from '../record/states.js';

type LastState = SessionRecord['lastState'];

/** Everything Faro reads about one session to place it on the board. */
export type SessionSignals = {
  /** ISO: when the board looks. */
  now: string;
  agent: Agent;
  background?: boolean;
  /** Where the session was last seen, and since when. */
  last: LastState;
  /** Stopped by Mesa: its last state stands. */
  ended: boolean;
  /** The latest hook event (sessions/events), its payload as logged. */
  event?: { at: string; event: string; payload?: unknown };
  /** The agent listing's row, while it lists the session. */
  listed?: Pick<AgentProcess, 'status' | 'waitingFor'>;
  /** Its tmux window, when Mesa runs it; `exists: false` when the window is gone. */
  window?: { exists: boolean; dead: boolean; deadStatus?: number; deadSignal?: string };
  /** The pane's last lines, read only when no hook or listing speaks. */
  tail?: string;
  /** What the chosen model placed from that very screen, when its answer was accepted (#461). */
  placed?: { state: SessionState; confidence: number; source: SystemOneProvider };
  /** The project's priority from its mesa.yaml, 0 to 1. */
  priority: number;
};

/** A hook younger than this settles a session's state without the listing (#896). */
export const FRESH_MS = 60_000;
/** The listing trails a hook by about 0.3 s (the spike): a newer wait does not yield to it. */
const LISTING_LAG_MS = 2_000;
/**
 * ADR-0003's tiers; a hook older than a minute counts for less, until the listing agrees. The
 * listing's own (0.85) is its agent's (`AGENTS[agent].listing.state`).
 */
const HOOK = 0.95;
const STALE_HOOK = 0.8;
/** A dead or vanished window is a process fact (CONTEXT.md, Session state). */
export const PROCESS = 0.85;

/** An exited agent's state: `failed` for a signal or a nonzero status, else `done`. */
export const exitState = (pane: { deadStatus?: number; deadSignal?: string }) =>
  pane.deadSignal || (pane.deadStatus ?? 0) !== 0 ? ('failed' as const) : ('done' as const);
/** The tail is display, not truth: 0.6 at most (ADR-0003 amendment). */
const TAIL = 0.6;

/**
 * Where a session is, by ADR-0003's order: a stopped session keeps its state; a dead or gone
 * window is a process fact (a session already done or failed stays so); then the latest hook
 * event, which yields a wait to a later listing that says the agent moved on (a denial fires no
 * hook), but an idle one not to a listing's working while its Stop names background work;
 * then the listing; then what the chosen model placed from the screen; then the tail.
 * With no signal at all the last state stands. `at` is when the state began: the hook event's
 * time, else when it was first seen.
 */
export function classify(s: SessionSignals): LastState {
  const seen = (state: SessionState, confidence: number, source: LastState['source']) => ({
    state,
    confidence,
    source,
    at: state === s.last.state ? s.last.at : s.now,
  });
  if (s.ended) return s.last;
  // The agent's own readers say what its hooks, listing, and screen mean.
  const reader = AGENTS[s.agent];
  const fromHook = s.event && reader.hookState?.(s.event.event, s.event.payload);
  const listing = s.listed && reader.listing.state(s.listed);
  if (s.window && (!s.window.exists || s.window.dead) && !listing) {
    // A background pane is only a view, and a failed listing proves nothing about the agent.
    if (s.background) return s.last;
    if (FINAL_STATES.has(s.last.state)) return s.last;
    if (s.event && (fromHook === 'done' || fromHook === 'failed')) {
      return { state: fromHook, confidence: HOOK, source: 'hook', at: s.event.at };
    }
    return seen(s.window.dead ? exitState(s.window) : 'done', PROCESS, 'tmux');
  }
  if (fromHook && s.event) {
    const age = Date.parse(s.now) - Date.parse(s.event.at);
    const movedOn = WAITING_STATES.has(fromHook) ? age > LISTING_LAG_MS : age >= FRESH_MS;
    // A finished turn's listing reads working while the background work its Stop names runs;
    // that work's notices start a turn with a hook of their own (docs/spikes/state-signals.md).
    const backgroundWork =
      fromHook === 'idle' &&
      listing?.state === 'working' &&
      Boolean(reader.backgroundWork?.(s.event.event, s.event.payload));
    if (listing && listing.state !== fromHook && movedOn && !backgroundWork) {
      return seen(listing.state, listing.confidence, 'listing');
    }
    // Running work the Stop names explains a busy listing, so it does not make the idle less sure:
    // a parent with a server in the background still gets its child reports (idle delivery).
    const sure = age < FRESH_MS || listing?.state === fromHook || backgroundWork;
    const confidence = sure ? HOOK : STALE_HOOK;
    return { state: fromHook, confidence, source: 'hook', at: s.event.at };
  }
  if (listing) return seen(listing.state, listing.confidence, 'listing');
  if (s.placed) return seen(s.placed.state, s.placed.confidence, s.placed.source);
  const fromTail = s.tail === undefined ? undefined : reader.screen.state(s.tail);
  if (fromTail) return seen(fromTail, TAIL, 'tmux');
  return s.last;
}

/**
 * A board row's place: its state, its attention (0 to 1), and the Decision behind them, which a
 * state Mesa holds (queued, stopped) has none of.
 */
export type Placement = { lastState: LastState; attention: number; decision?: Decision };
