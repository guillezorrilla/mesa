// What the phone asks the Mac and what the Mac answers (ADR-0027, the request layer): a request
// names a call and an id, the response carries that id with the call's result or an error, and an
// update is a change the Mac pushes on its own. Each travels as one sealed message (envelope.ts),
// cut into parts when it does not fit one box (chunk.ts).
import { z } from 'zod';
import { automationCalls, automationResults } from './automations.js';
import { botCalls, botResults } from './bots.js';
import { changesCalls, changesResults } from './changes.js';
import { crewCalls, crewResults, phoneReport } from './crew.js';
import { inboxCalls, inboxResults } from './inbox.js';
import { prsCalls, prsResults } from './prs.js';
import { pushesCalls, pushesResults } from './pushes.js';
import { settingsCalls, settingsResults } from './settings.js';
import { startCalls, startResults } from './start.js';
import { queuedMessage, steerCalls, steerResults } from './steer.js';
import { phoneStep, stepCalls, stepResults } from './steps.js';
import { terminalCalls, terminalResults } from './terminal.js';
import { usageCalls, usageResults } from './usage.js';

/** One session as the phone lists it: the board row cut to what a list shows (about 200 bytes). */
export const phoneRow = z.object({
  id: z.string(),
  title: z.string(),
  project: z.string().nullable(),
  /** A session state (CONTEXT.md); a string, so a newer Mac's state still reaches an older app. */
  state: z.string(),
  /** When it entered `state`. */
  since: z.string(),
  /** How much of its context window it has used, in percent, once read. */
  context: z.number().nullable(),
  unread: z.boolean(),
  /** A waiting session's pending prompt in one line; none while it waits on none Mesa reads. */
  ask: z.string().optional(),
  /** How many replies wait for its turn to end (CONTEXT.md, Queued message); none when absent. */
  queued: z.number().optional(),
  /** A plain terminal session (CONTEXT.md): no replies; typed into a line or a key at a time. */
  terminal: z.literal(true).optional(),
  /** Its agent (AGENT_NAMES), as a string like `state`; a terminal and an older Mac send none. */
  agent: z.string().optional(),
  /** The session it reports to now, so a crew lists as one block; none for one that has none. */
  parent: z.string().optional(),
  /** A worker's newest report kind and open question, separate from its live state. */
  report: phoneReport.pick({ kind: true }).optional(),
  asking: z.boolean().optional(),
});
export type PhoneRow = z.infer<typeof phoneRow>;

/** A reply's text in order, its fenced code blocks apart so each can be copied. */
export const replySegment = z.object({ code: z.boolean(), text: z.string() });
export type ReplySegment = z.infer<typeof replySegment>;

/** How many of the agent's replies the session screen gets: by default, and at most. */
export const SESSION_REPLIES = { first: 5, most: 20 };

/** What the session screen shows: the row, its goal, its latest replies and its output tail. */
export const phoneDetail = z.object({
  row: phoneRow,
  /** Capabilities confirmed for this session by the Mac. */
  photos: z.literal(true).optional(),
  settings: z.literal(true).optional(),
  terminalModel: z.literal(true).optional(),
  /** This Mac can search beyond the live window, on explicit request. */
  chatSearch: z.literal(true).optional(),
  goal: z.string().nullable(),
  /**
   * The conversation newest first: the agent's replies and, from a newer Mac, the person's
   * prompts among them (`from: 'you'`). Each id is its text's revision, so a list keeps it.
   */
  replies: z.array(
    z.object({
      id: z.string(),
      at: z.string().nullable(),
      segments: z.array(replySegment),
      sendId: z.string().optional(),
      streaming: z.boolean().optional(),
      commandOutput: z.string().optional(),
      footer: z
        .object({
          model: z.string().optional(),
          elapsedMs: z.number().optional(),
          error: z.string().optional(),
          usage: z
            .object({
              inputTokens: z.number().optional(),
              outputTokens: z.number().optional(),
              cacheCreationTokens: z.number().optional(),
              cacheReadTokens: z.number().optional(),
            })
            .optional(),
        })
        .optional(),
      from: z.enum(['agent', 'you']).default('agent'),
    }),
  ),
  /**
   * What the agent did among these replies, newest first, for a phone that names a count; an
   * older Mac sends none, so its chat shows replies alone.
   */
  steps: z.array(phoneStep).optional(),
  /**
   * The id of the step among `steps` the agent is on now (#1153); an older Mac, or an agent on
   * none, sends none, and a working session's chat then says only that it works.
   */
  current: z.string().optional(),
  /** Older replies than these exist, for asking with a larger `replies`. */
  more: z.boolean().default(false),
  tail: z.array(z.string()),
  /** Replies waiting for its turn to end; an older Mac sends none. */
  queued: z.array(queuedMessage).default([]),
  /** Archived: off the board, and its menu offers Unarchive. */
  archived: z.boolean().default(false),
});
export type PhoneDetail = z.infer<typeof phoneDetail>;

const promptOptions = z.array(
  z.object({ id: z.string(), label: z.string(), description: z.string().optional() }),
);

/** A session's pending prompt (core's PendingPrompt, CONTEXT.md), as the prompt card shows it. */
export const phonePrompt = z.discriminatedUnion('status', [
  z.object({
    status: z.literal('pending'),
    id: z.string(),
    kind: z.enum(['permission', 'question']),
    tool: z.string().optional(),
    summary: z.string(),
    options: promptOptions,
    freeText: z.boolean(),
    /** Several questions, or one that takes several choices, for a phone that asked for them. */
    questions: z
      .array(z.object({ question: z.string(), multi: z.boolean(), options: promptOptions }))
      .optional(),
  }),
  z.object({ status: z.literal('unsupported'), reason: z.string() }),
]);
export type PhonePrompt = z.infer<typeof phonePrompt>;

/** An offset only resumes a matching passage in the message named by before. */
const validSearchCursor = ({ before, offset }: { before?: number; offset?: number }) =>
  offset === undefined || before !== undefined;

/**
 * The calls the Mac answers: the board, one session, marking one read or unread, its pending
 * prompt, answering that prompt (`prompt` is its id, so an answer to an older one is stale), a
 * crew's, steering one (steer.ts), reviewing a session's changes (changes.ts), the Inbox,
 * usage and push settings, starting work (start.ts), and pull requests (prs.ts).
 */
export const phoneCall = z.discriminatedUnion('method', [
  z.object({ method: z.literal('sessions') }),
  z
    .object({
      method: z.literal('chat-search'),
      id: z.string(),
      query: z.string().min(1).max(200),
      before: z.number().int().positive().optional(),
      offset: z.number().int().positive().optional(),
    })
    .refine(validSearchCursor),
  z.object({
    method: z.literal('session'),
    id: z.string(),
    /** How many of the agent's replies to send; an older Mac sends its first 5. */
    replies: z.number().int().min(1).max(SESSION_REPLIES.most).optional(),
  }),
  /**
   * Subscribes to one session while its screen is open (#1128): the Mac pushes its detail, and a
   * terminal's output, in an `update` (watched) each time its files change, until `unwatch` or
   * until WATCH_MS pass with no `watch` again. An older Mac answers neither, so the phone polls.
   */
  z.object({
    method: z.literal('watch'),
    id: z.string(),
    /** How many of the agent's replies each pushed detail holds, as the `session` call's. */
    replies: z.number().int().min(1).max(SESSION_REPLIES.most).optional(),
    /** What its window prints is pushed raw as it comes (`stream`), for the phone's terminal. */
    stream: z.boolean().optional(),
  }),
  z.object({ method: z.literal('unwatch'), id: z.string() }),
  z.object({ method: z.literal('mark'), id: z.string(), unread: z.boolean() }),
  /**
   * `questions` says this phone shows a prompt of several questions; without it, as from an older
   * one, the Mac calls such a prompt unsupported.
   */
  z.object({ method: z.literal('prompt'), id: z.string(), questions: z.boolean().optional() }),
  z.object({
    method: z.literal('answer'),
    id: z.string(),
    prompt: z.string(),
    option: z.string().optional(),
    text: z.string().max(4000).optional(),
    /** Every answer to a prompt of several questions, in order, in place of the two above. */
    answers: z
      .array(z.object({ option: z.string().optional(), text: z.string().max(4000).optional() }))
      .min(1)
      .max(20)
      .optional(),
  }),
  ...automationCalls,
  ...botCalls,
  ...crewCalls,
  ...inboxCalls,
  ...usageCalls,
  ...pushesCalls,
  ...steerCalls,
  ...changesCalls,
  ...prsCalls,
  ...terminalCalls,
  ...stepCalls,
  ...settingsCalls,
  ...startCalls,
]);
export type PhoneCall = z.infer<typeof phoneCall>;

/** Each call's result, checked by the side that asked. */
export const callResults = {
  sessions: z.object({ rows: z.array(phoneRow) }),
  session: phoneDetail,
  'chat-search': z
    .object({
      hits: z.array(
        z
          .object({
            from: z.enum(['you', 'agent', 'steps', 'command']),
            at: z.string().nullable(),
            text: z.string(),
            clipped: z.boolean(),
            start: z.number().int().nonnegative(),
            end: z.number().int().positive(),
          })
          .refine(({ text, start, end }) => start < end && end <= text.length),
      ),
      before: z.number().int().positive().optional(),
      offset: z.number().int().positive().optional(),
    })
    .refine(validSearchCursor),
  watch: z.object({}),
  unwatch: z.object({}),
  mark: z.object({}),
  prompt: phonePrompt,
  /** Answered, or stale: the session no longer waits on that prompt. */
  answer: z.object({ status: z.enum(['answered', 'stale']) }),
  ...automationResults,
  ...botResults,
  ...crewResults,
  ...inboxResults,
  ...usageResults,
  ...pushesResults,
  ...steerResults,
  ...changesResults,
  ...prsResults,
  ...terminalResults,
  ...stepResults,
  ...settingsResults,
  ...startResults,
};
export type CallResult<M extends PhoneCall['method']> = z.infer<(typeof callResults)[M]>;

/**
 * The phone's request. Asking for `sessions` also asks for updates (updateMessage) for a while
 * (WATCH_MS), so a phone that stops asking stops costing the Mac and the broker anything.
 */
export const requestMessage = z.object({
  kind: z.literal('request'),
  id: z.string().min(1).max(64),
  call: phoneCall,
});

/** The Mac's answer to the request with this `id`: its result, or why there is none. */
export const responseMessage = z.object({
  kind: z.literal('response'),
  id: z.string(),
  result: z.unknown().optional(),
  error: z.string().optional(),
});

/** A watched session as pushed: its detail and a terminal's output, each only when it changed. */
export const watchedSession = z.object({
  id: z.string(),
  detail: phoneDetail.optional(),
  /** A plain terminal's live output, as the `output` call's lines. */
  output: z.array(z.string()).optional(),
  /**
   * What its window printed from byte `from` to `to` of its output log, raw, for a watch that
   * asked for the stream; a `from` the phone has not reached says it missed some, and reads the
   * screen again.
   */
  stream: z
    .object({ from: z.number().int().min(0), to: z.number().int().min(0), data: z.string() })
    .optional(),
});
export type WatchedSession = z.infer<typeof watchedSession>;

/**
 * Rows whose slim row changed since the last update, the ids that left the board, and every id
 * in the Mac's attention order now, so a row that moved keeps its rank (none when only watched
 * sessions changed); and the watched sessions that changed, which an older phone never asks for.
 */
export const updateMessage = z.object({
  kind: z.literal('update'),
  rows: z.array(phoneRow),
  gone: z.array(z.string()),
  order: z.array(z.string()),
  watched: z.array(watchedSession).optional(),
});

export type UpdateMessage = z.infer<typeof updateMessage>;

/** How often the phone asks for its watch again, well inside WATCH_MS so it never lapses while open. */
export const REWATCH_MS = 60_000;
