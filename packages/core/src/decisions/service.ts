import { AGENTS } from '../agents/agents.js';
import type { MesaContext } from '../context.js';
import { clip } from '../lib/clip.js';
import { MesaError } from '../lib/result.js';
import { daysBefore } from '../lib/time.js';
import { DECISIONS_EXPERIMENTAL_DEFAULT } from '../profile/config.js';
import type { Recorded } from '../receipts/recorder.js';
import { sessionTranscript } from '../sessions/native/responses.js';
import { projectLabel } from '../sessions/record/general.js';
import type { SessionRecord } from '../sessions/record/record.js';
import type { Stdio } from '../vault/mount/mcp-server.js';
import { adviceEntry, alreadySent, turnAdvice } from './delivery.js';
import {
  claimOf,
  claimsDone,
  doneAdvice,
  doneEntry,
  turnEvidence,
  unsupported,
} from './done-check.js';
import {
  ASSIST_MODES,
  type AssistMode,
  DEADLINE_MS,
  type EvaluateDeps,
  type Evaluation,
  evaluate,
  NO_MODEL,
} from './evaluate.js';
import type { Faro } from './faro.js';
import { type SiteMeasure, siteMeasure } from './measured.js';
import { PER_TURN_MS, TURN_EXIT_MS } from './models.js';
import { PACKET_CHARS, type Packet } from './packet.js';
import { answerRequest, type DecisionAnswer, decisionRequest, REQUEST_SITES } from './request.js';
import { decisionBinding } from './scope.js';
import { DECISION_TOOLS, serveDecisions } from './server.js';
import { type DecisionUse, sessionDecisions } from './session-decisions.js';
import { type SiteMode, siteMode } from './site-mode.js';
import { ACCEPT_AT } from './sites.js';
import type { Decision, DecisionsModel } from './types.js';

// Decision assistance for sessions (ADR-0019, CONTEXT.md Decision assistance): scoped context and
// advice for one live session, through `mesa decisions evaluate|context|advise` (which a session's
// agent calls through the mesa skill), and the app's session details. Routine calls keep nothing but the
// session's bounded use; only an explicit decision with a rationale writes a receipt.

export type EvaluateOptions = {
  /** The session, for a person outside a Mesa window; inside one, only its own. */
  session?: string;
  mode?: AssistMode;
  signal?: AbortSignal;
  /** Only an answer made before (evaluate's readyOnly). */
  readyOnly?: boolean;
  /** The clock time (ms) the whole call ends by: a model is asked only for what is left of it. */
  until?: number;
  /** Keep this one as a decision receipt, with why it matters. */
  rationale?: string;
};

export function decisionAssistance(ctx: MesaContext, faro: Pick<Faro, 'ask' | 'decide'>) {
  const model = () => ctx.configIfAny()?.decisions.model ?? 'none';
  const experimental = () =>
    ctx.configIfAny()?.decisions.experimental ?? DECISIONS_EXPERIMENTAL_DEFAULT;
  const stateOf = (id: string) => sessionDecisions({ ...ctx, dir: ctx.paths.decisions }, id);
  /** The live session a call serves, or a usage error saying why none. */
  const bound = (given?: string): SessionRecord => {
    const binding = decisionBinding(ctx, given);
    if ('refused' in binding) throw new MesaError('usage', binding.refused);
    return binding.session;
  };
  /** Whether the person turned assistance off for this session. */
  const turnedOff = (session: SessionRecord) => stateOf(session.id).read().off === true;
  /** Why `session` gets no advice now, or undefined. */
  const off = (session: SessionRecord) =>
    model() === 'none'
      ? NO_MODEL
      : turnedOff(session)
        ? `decision assistance is off for session ${session.id}`
        : undefined;

  /** Answers a request for a session: ephemeral, or kept as one decision receipt. */
  const answer = async (
    session: SessionRecord,
    raw: unknown,
    {
      mode = 'on-demand',
      signal,
      rationale,
      readyOnly,
      until,
    }: Omit<EvaluateOptions, 'session'> = {},
  ): Promise<DecisionAnswer & { receipt?: Recorded<Decision>['receipt'] }> => {
    const request = decisionRequest(raw);
    if (rationale !== undefined && mode !== 'on-demand')
      throw new MesaError('usage', 'only an on-demand decision is kept');
    const active = model();
    const disabled = active !== 'none' && turnedOff(session);
    const memory = stateOf(session.id).memory;
    let receipt: Recorded<Decision>['receipt'] | undefined;
    const ask: EvaluateDeps['ask'] = async (state, questions, full, options) => {
      // What the call's budget leaves after reading the vault and the ready answers.
      const deadlineMs =
        until === undefined ? full : Math.max(0, Math.min(full, until - ctx.clock().getTime()));
      if (rationale === undefined) return faro.ask(state, questions, deadlineMs, options);
      const recorded = await faro.decide(state, questions, { session: session.id, rationale });
      receipt = recorded.receipt;
      return recorded.result;
    };
    const run = async (packet: Packet, revision?: string): Promise<Evaluation> =>
      disabled
        ? {
            site: packet.site,
            mode,
            status: 'unavailable',
            reason: off(session) ?? '',
            latencyMs: 0,
          }
        : evaluate(
            {
              model: active,
              experimental: experimental(),
              ask,
              clock: ctx.clock,
              // A kept decision is asked anew, so its receipt holds a real answer.
              memory: rationale === undefined ? memory : { ...memory, ready: () => undefined },
            },
            packet,
            {
              mode,
              ...(signal ? { signal } : {}),
              ...(revision ? { revision } : {}),
              ...(readyOnly ? { readyOnly } : {}),
            },
          );
    const answered = await answerRequest(
      { vault: ctx.vaultOf(), store: ctx.store },
      session,
      request,
      run,
      mode,
    );
    return receipt === undefined ? answered : { ...answered, receipt };
  };

  /**
   * Automatic advice for `session`, a live record its own hook already checked (ADR-0019): the
   * scoped context of `query` (else its saved goal) at the relevance site, all within the per-turn
   * deadline (PER_TURN_MS, ADR-0019: the ready read and any live ask together, the ask getting
   * only what is left), or only a ready answer; the words to send, or nothing (off, no model, a
   * miss, an abstention, a late or failed call). What is sent is noted as observed.
   */
  /** A turn hook's deadline: when its work ends, and a signal that aborts then. */
  const turnDeadline = () => {
    // The budget counts from the hook process's own start when the entrypoint gives it.
    // The whole hook, start-up to exit, stays inside PER_TURN_MS: the work ends TURN_EXIT_MS early.
    const until = (ctx.processStartedAt ?? ctx.clock()).getTime() + PER_TURN_MS - TURN_EXIT_MS;
    return { until, signal: AbortSignal.timeout(Math.max(0, until - ctx.clock().getTime())) };
  };

  const advise = async (
    session: SessionRecord,
    query: string | undefined,
    { readyOnly }: { readyOnly?: boolean } = {},
  ): Promise<string | undefined> => {
    const { until, signal } = turnDeadline();
    const asked = query?.trim() || session.goal?.trim();
    if (!asked || off(session)) return undefined;
    const provider = model();
    const context = await answer(
      session,
      { site: 'relevance', query: clip(asked, 500) },
      { mode: 'automatic', signal, until, readyOnly },
    );
    const scoped = 'sources' in context ? context : undefined;
    const advice = scoped && turnAdvice(scoped);
    const repeat =
      scoped !== undefined &&
      advice !== undefined &&
      alreadySent(ctx.decisionLog, ctx.clock(), scoped);
    const text = repeat ? undefined : advice;
    if (text) stateOf(session.id).saw('advice');
    // A ready-only read (Antigravity's, before each of its model calls) asks nothing: not logged,
    // so it is never held back as a repeat either.
    if (scoped && provider !== 'none' && !readyOnly)
      ctx.decisionLog.append(
        adviceEntry(scoped, session.project, provider, text ? 'sent' : repeat ? 'repeat' : 'none'),
      );
    return text;
  };

  /**
   * A turn's done check for `session` (done-check.ts): when `reply`, the turn's last, calls the
   * work done, it is asked at the evidence site over what the turn ran in its transcript, inside
   * the per-turn deadline as advise is; the words to continue the turn with when the model is sure
   * the evidence is missing, else nothing. A turn that ran nothing is not asked: its reply answers,
   * it does not report work. Each ask is a Decision log line.
   */
  const checkDone = async (session: SessionRecord, reply: string): Promise<string | undefined> => {
    const { until, signal } = turnDeadline();
    if (!claimsDone(reply) || off(session) || session.agent === 'terminal') return undefined;
    const file = sessionTranscript(ctx, session.id);
    const turn = file && AGENTS[session.agent].transcripts?.messages(file);
    const evidence = turn ? turnEvidence(turn) : '';
    if (!evidence) return undefined;
    const provider = model();
    const { evaluation } = await answer(
      session,
      { site: 'evidence', claim: claimOf(reply), evidence },
      { mode: 'automatic', signal, until },
    );
    const text = unsupported(evaluation) ? doneAdvice(evaluation) : undefined;
    if (text) stateOf(session.id).saw('advice');
    if (provider !== 'none')
      ctx.decisionLog.append(doneEntry(evaluation, session, provider, text !== undefined));
    return text;
  };

  return {
    checkDone,
    /** A decision request answered for the session (DecisionRequestSchema). */
    evaluate: async (raw: unknown, { session, ...options }: EvaluateOptions = {}) => {
      const asking = bound(session);
      const answered = await answer(asking, raw, options);
      // From the session's own window, with a model to ask: its agent asked, as the mesa skill
      // teaches (ADR-0031).
      if (session === undefined && model() !== 'none') stateOf(asking.id).saw('tool');
      return answered;
    },
    advise,
    /**
     * The saved goal's answer, asked as its agent starts (`mesa decisions prepare`, which the
     * window runs before it): the evaluation, kept as a ready answer for the first turn.
     */
    prepare: async (given?: string) => {
      const session = bound(given);
      const why = off(session);
      if (why || !session.goal?.trim())
        return { session: session.id, prepared: false, reason: why ?? 'no saved goal' };
      const context = await answer(session, { site: 'relevance' }, { mode: 'automatic' });
      return {
        session: session.id,
        prepared: context.evaluation.status !== 'unavailable',
        evaluation: context.evaluation,
      };
    },
    /** What the session's delivery status reads: the model, whether it is off, and what was seen. */
    assistState: (session: SessionRecord) => {
      const state = stateOf(session.id).read();
      return {
        model: model(),
        experimental: experimental(),
        off: state.off === true,
        seen: state.seen ?? {},
      };
    },
    /** What the session's details show: each site's mode, the deadlines, and recent use. */
    status: (given?: string) => {
      const session = bound(given);
      const active = model();
      const state = stateOf(session.id).read();
      const opted = experimental();
      return {
        session: session.id,
        project: projectLabel(session.project),
        model: active,
        off: state.off === true,
        sites: REQUEST_SITES.map((site) => {
          // Turned off for this session, every site is off.
          const { mode, experimental } = state.off
            ? { mode: 'off' as const, experimental: false }
            : siteMode(active, site, opted);
          return {
            site,
            mode,
            ...(active === 'none' ? {} : { acceptAt: ACCEPT_AT[active][site] }),
            ...(experimental ? { experimental: true as const } : {}),
            ...(active === 'none' ? {} : { measured: siteMeasure(active, site) }),
          };
        }),
        deadlines: Object.fromEntries(
          ASSIST_MODES.map((m) => [m, DEADLINE_MS[m]]),
        ) as typeof DEADLINE_MS,
        packetChars: PACKET_CHARS,
        ready: state.ready.length,
        use: [...state.use].reverse(),
      };
    },
    /** The Decision log of the last `days` days, newest first, for one session when given. */
    log: ({ days = 7, session }: { days?: number; session?: string } = {}) =>
      ctx.decisionLog.read({
        since: daysBefore(ctx.clock(), days),
        ...(session ? { session } : {}),
      }),
    /** Turns assistance off for a session, or back on. */
    setOff: (off: boolean, given?: string) => {
      const session = bound(given);
      return { session: session.id, off, changed: stateOf(session.id).setOff(off) };
    },
    /** The decision tools a ready server lists. */
    tools: () => DECISION_TOOLS,
    /** Serves decision_evaluate on `io` until its input ends, to this process's session. */
    mcp: (io: Stdio, version: string) =>
      serveDecisions(io, version, {
        bind: () => decisionBinding(ctx),
        off,
        answer: async (session, args, signal) => {
          const answered = await answer(session, args, { signal });
          stateOf(session.id).saw('tool');
          return answered;
        },
      }),
  };
}

export type DecisionAssistance = ReturnType<typeof decisionAssistance>;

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
