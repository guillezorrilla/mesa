import { z } from 'zod';
import { AgentSchema } from '../../agents/agents.js';
import { ContextUseSchema } from '../../agents/context-use.js';
import { SYSTEM_ONE_PROVIDERS } from '../../decisions/systemone.js';
import { ULID } from '../../lib/ids.js';
import { ITEM_SOURCES } from '../../sources/items.js';
import { SESSION_ID_PATTERN as SHORT_ID } from './id.js';

import { SESSION_STATES } from './states.js';
import { WORKFLOW_STATUSES } from './workflow-status.js';

export { isSessionId } from './id.js';

// A session record's shape and the rules on it (CONTEXT.md, Session); the store keeps them.

const FOREIGN = 'ext-';
/**
 * A foreign session's board id (CONTEXT.md): `ext-<pid>`, or `ext-<agent session id>` from a
 * listing that names no process (Codex's). No record has it, so every lookup refuses it.
 */
export const foreignId = (p: { pid?: number; agentSessionId: string }) =>
  `${FOREIGN}${p.pid ?? p.agentSessionId}` as const;

/** A session's own git worktree (CONTEXT.md, Worktree): the primary's, and each additional project's. */
const WorktreeSchema = z.strictObject({
  path: z.string(),
  branch: z.string(),
  base: z.string().optional(),
});

/** How a session's agent runs (ADR-0029): its own TUI, or under `mesa host` in its window. */
export const VIEWS = ['terminal', 'structured'] as const;
export type View = (typeof VIEWS)[number];

const SessionRecordFields = z.strictObject({
  /** Short: typed in `mesa stop <id>`. */
  id: z.string().regex(SHORT_ID),
  kind: z.enum(['interactive', 'run', 'terminal']),
  /** A reserved name for profile-owned General sessions, otherwise a registered project. */
  project: z.string(),
  agent: z.union([AgentSchema, z.literal('terminal')]),
  /** Native startup mode; absent keeps the provider's own default. */
  mode: z.literal('plan').optional(),
  /** Its own model and effort (`mesa open --model --effort`), which a resume keeps; absent, the agent's default. */
  model: z.string().optional(),
  effort: z.string().optional(),
  /** The last permission mode or Codex approval preset, kept in either view. */
  agentMode: z.string().optional(),
  /** Claude's native background handle; its terminal is only a view of that process. */
  backgroundId: z
    .string()
    .regex(/^[0-9a-f]{8}$/)
    .optional(),
  background: z.literal(true).optional(),
  /** Listed in API Studio until explicitly moved to the main sidebar. */
  apiAsk: z.literal(true).optional(),
  /** Claude Code's session UUID, or Codex's thread id. */
  agentSessionId: z.string().optional(),
  /** The conversation a Structured fork starts as a copy of, until it has one of its own. */
  forkOf: z.string().optional(),
  forkPoint: z.string().optional(),
  forkCut: z.string().optional(),
  /**
   * How its agent runs (ADR-0029): `structured`, under `mesa host` in its window; absent or
   * `terminal`, the agent's own TUI.
   */
  view: z.enum(VIEWS).optional(),
  /** The first prompt the agent was started with (CONTEXT.md, Goal). */
  goal: z.string().optional(),
  /** The goal ends with the worker brief (CONTEXT.md, Worker brief). */
  brief: z.literal(true).optional(),
  /** A worker kept awake after it reports (`mesa worker --keep-awake`), not put to sleep. */
  keepAwake: z.literal(true).optional(),
  /**
   * Its coordinator's latest answer to its permission prompt for the person (`mesa reports
   * deny|allow`, ADR-0003): the answer, the coordinator, its reason, the tool and when.
   */
  coordinatorAnswer: z
    .strictObject({
      answer: z.enum(['allow', 'deny']),
      by: z.string(),
      reason: z.string(),
      tool: z.string().optional(),
      at: z.string(),
    })
    .optional(),
  /** The task it was started for (`mesa worker --task`; CONTEXT.md, Task). */
  task: z.string().optional(),
  pinContext: z.string().optional(),
  pinRefresh: z.literal(true).optional(),
  /** Provenance assigned before an automation's agent starts. */
  automation: z
    .strictObject({
      rule: z.string().min(1).max(80),
      run: z.string().regex(ULID),
      /** The monitor check before it did not do its work, which the person was told. */
      troubled: z.boolean().optional(),
    })
    .optional(),
  /** How a bot's monitor check went (CONTEXT.md, Check result); none when it recorded nothing. */
  checked: z
    .strictObject({
      at: z.string(),
      text: z.string(),
      /** It added or changed a finding. */
      found: z.boolean().optional(),
      /** The source it could not read, and the setup step. */
      blocked: z.string().optional(),
      /** Its turn failed. */
      failed: z.boolean().optional(),
    })
    .optional(),
  /** The session this one was started from (CONTEXT.md, Parent session). */
  parent: z.string().regex(SHORT_ID).optional(),
  /**
   * The session a skill run is about (mesa run --session): its output log was the agent's stdin,
   * and where the skill's output lands may name it (skills/landing.ts).
   */
  about: z.string().regex(SHORT_ID).optional(),
  /** A failed run keeps its outcome when the hook and waiter both finish it. */
  runFailure: z.string().optional(),
  /**
   * Its Vault capture (CONTEXT.md): the vault-capture run over its conversation, claimed under the
   * record's lock so its end signals start one; then the notes it saved and its receipt, or why
   * it failed.
   */
  capture: z
    .strictObject({
      run: z.string().regex(SHORT_ID).optional(),
      at: z.iso.datetime(),
      state: z.enum(['running', 'done', 'failed']),
      notes: z.array(z.string()).optional(),
      /** Its receipt's vault path. */
      receipt: z.string().optional(),
      reason: z.string().optional(),
      /** The newest message a landed capture was given: a later one reads only newer messages. */
      through: z.iso.datetime().optional(),
      /** How many messages at this exact time were already included. */
      throughCount: z.number().int().nonnegative().optional(),
      /** While running: the newest message its run was given, `through` once it lands. */
      upTo: z.iso.datetime().optional(),
      upToCount: z.number().int().nonnegative().optional(),
      spanSize: z.number().int().positive().optional(),
      spanHash: z.string().optional(),
    })
    .optional(),
  /** Note and redacted conversation hashes for local source lookup. */
  captureSources: z
    .record(
      z.string(),
      z.object({
        version: z.string(),
        digest: z.string(),
        size: z.number().int().positive(),
        after: z.iso.datetime().optional(),
        skip: z.number().int().nonnegative().optional(),
      }),
    )
    .optional(),
  /** The session it waits on, while queued, and the one it waited on after (CONTEXT.md, Queued session). */
  after: z.string().regex(SHORT_ID).optional(),
  /**
   * A queued session's start, still to come: the worktree it gets then (mesa open --after
   * --branch), the additional projects that each get one on that branch too (--with), and
   * `claimedAt`, set under the record's lock by whoever starts it, so it starts once. Gone once it
   * starts.
   */
  pending: z
    .strictObject({
      branch: z.string().optional(),
      base: z.string().optional(),
      with: z.array(z.string()).min(1).optional(),
      claimedAt: z.iso.datetime().optional(),
    })
    .optional(),
  /** What a person calls it (mesa rename, mesa adopt --name). */
  name: z.string().optional(),
  /**
   * What its agent calls it, as the listing last named it (Claude Code's /rename), else the name
   * Mesa made from its prompts (autoName); `name` wins.
   */
  agentName: z.string().optional(),
  /** The last ask for a name autoName made (nameAsk), so it asks each once. */
  nameAsked: z.string().optional(),
  /**
   * The git branch its agent last worked on, as its transcript names it (refreshReadings); empty
   * when it names none (a folder outside git), so it is not read again until the next turn.
   */
  gitBranch: z.string().optional(),
  /**
   * Its agent finished work no one has looked at yet, or a person marked it so (CONTEXT.md,
   * Unread).
   */
  unread: z.literal(true).optional(),
  /**
   * When a person last had it open in Mesa (mesa read): a turn that finished before then sends no
   * banner.
   */
  seenAt: z.iso.datetime().optional(),
  /** A person's workflow label, independent of Faro's observed agent state. */
  workflowStatus: z.enum(WORKFLOW_STATUSES).optional(),
  /** The one line its agent last said it is on (CONTEXT.md, Progress line), and when. */
  progress: z.strictObject({ text: z.string(), at: z.iso.datetime() }).optional(),
  /** Who the Managed config said it was for when it was made (CONTEXT.md, Audit log). */
  org: z.string().optional(),
  person: z.string().optional(),
  /** Started outside Mesa, then adopted (CONTEXT.md, Adopted session). */
  adopted: z.literal(true).optional(),
  /**
   * Its agent was launched with the mesa-vault, and mesa-decisions, MCP servers mounted: written
   * before ADR-0031 took the mounts away, kept so those records still read, and read by nothing.
   */
  vaultMounted: z.literal(true).optional(),
  decisionsMounted: z.literal(true).optional(),
  /**
   * The folder its agent runs in, when Mesa did not start it there: an adopted session's own, where
   * claude keeps its conversation, or one its agent moved to (refreshReadings). Read through
   * sessionFolder, which puts it before the worktree.
   */
  cwd: z.string().optional(),
  /** The git worktree it runs in (mesa open --branch; CONTEXT.md, Worktree). */
  worktree: WorktreeSchema.optional(),
  /**
   * Its child Setup session, which runs its own worktree's setup beside it (`setupWhile:
   * parallel`); an additional project's runs in a child named `Setup <project>`.
   */
  setupSession: z.string().optional(),
  /** Read only: the bare tmux window #901 ran that setup in before the Setup session (#985). */
  setupWindow: z.string().optional(),
  /**
   * The other projects it works in, each in its own worktree on the session's branch (mesa open
   * --with; CONTEXT.md, Additional project). Absent means none.
   */
  additional: z
    .array(z.strictObject({ project: z.string(), worktree: WorktreeSchema }))
    .min(1)
    .optional(),
  tmux: z.strictObject({ socket: z.string(), session: z.string(), window: z.string() }),
  startedAt: z.iso.datetime(),
  endedAt: z.iso.datetime().optional(),
  /**
   * Its main agent's last reply as the board read it once after the session ended (finalReply),
   * null when it had none: an ended session's hook log is not read again.
   */
  finalReply: z.strictObject({ text: z.string(), at: z.iso.datetime() }).nullable().optional(),
  /** Hidden from the active board while retaining the record and logs for later review. */
  archivedAt: z.iso.datetime().optional(),
  lastState: z.strictObject({
    state: z.enum(SESSION_STATES),
    confidence: z.number().min(0).max(1),
    at: z.iso.datetime(),
    /**
     * ADR-0003's signals (hook, listing, tmux, and tmux's pane-died hook), or Mesa's own action
     * (open, stop), or the hosted model that placed it from its screen (`jev`, `clef`; #461).
     * `adapter`, with the `basis` hash it saw, is what Faro's adapter saved before ADR-0020
     * removed it: such a record still loads, and its next reading replaces both.
     */
    source: z.enum([
      'hook',
      'listing',
      'tmux',
      'tmux-hook',
      'adapter',
      'mesa',
      ...SYSTEM_ONE_PROVIDERS,
    ]),
    basis: z.string().optional(),
  }),
  lastOutput: z.string().optional(),
  /** Current native browser element; cleared when its page or session changes. */
  browserSelection: z
    .strictObject({
      source: z.string().regex(/^[0-9a-f]{64}$/),
      revision: z.string().regex(/^[0-9a-f]{64}$/),
      ownerPid: z.number().int().positive(),
      ownerSocket: z.string().optional(),
    })
    .optional(),
  /** Its last context use reading (CONTEXT.md, Context use); absent while there is none. */
  context: ContextUseSchema.optional(),
  /**
   * What happened to the session that Mesa keeps: prompts sent to it and by it, its agent's
   * exit, and a handoff. Claude Code's hook events go to sessions/events/ instead.
   */
  events: z.array(
    z.discriminatedUnion('type', [
      z.strictObject({
        type: z.literal('send'),
        task: z.string().optional(),
        at: z.iso.datetime(),
        chars: z.number(),
        /** The session that sent it (mesa send --from). */
        from: z.string().regex(SHORT_ID).optional(),
        /** A person's words that the agent got as not the person's (ADR-0003). */
        labelled: z.boolean().optional(),
      }),
      /**
       * Its agent exited: tmux's pane-died hook said so (mesa hook tmux), or a run's end saw it
       * (endRun), with its exit status or the signal that killed it, as the dead pane showed.
       */
      z.strictObject({
        type: z.literal('exited'),
        at: z.iso.datetime(),
        status: z.number().int().optional(),
        signal: z.string().optional(),
      }),
      z.strictObject({
        type: z.literal('sent'),
        at: z.iso.datetime(),
        chars: z.number(),
        to: z.string().regex(SHORT_ID),
      }),
      z.strictObject({
        type: z.literal('review'),
        at: z.iso.datetime(),
        id: z.string().regex(/^[0-9a-f]{64}$/),
        source: z.string().regex(/^[0-9a-f]{64}$/),
        revision: z.string().regex(/^[0-9a-f]{64}$/),
        passage: z.string(),
        comment: z.string(),
        kind: z.enum(['response', 'change', 'browser', 'notes', 'pull-request']).optional(),
        /** The review notes a `notes` review sent, by id. */
        notes: z.array(z.string()).optional(),
        path: z.string().optional(),
        baseKind: z.enum(['HEAD', 'index']).optional(),
        base: z.string().optional(),
        staged: z.boolean().optional(),
        url: z.string().optional(),
        selector: z.string().optional(),
        status: z.enum(['pending', 'delivered', 'failed', 'uncertain']),
        reason: z.string().optional(),
      }),
      /**
       * Woke from sleep (mesa wake): hook events before it are the slept agent's, and its last
       * SessionEnd no longer says the session's state (CONTEXT.md, Sleeping session).
       */
      z.strictObject({ type: z.literal('woke'), at: z.iso.datetime() }),
      /**
       * Switched view (mesa sessions view, ADR-0029) at `at`, once the old process was gone: hook
       * events before it are that process's, as before a wake.
       */
      z.strictObject({
        type: z.literal('switched'),
        at: z.iso.datetime(),
        to: z.enum(VIEWS),
      }),
      /** Handed off (mesa handoff): to its successor, or, on the successor, from the session. */
      z.strictObject({
        type: z.literal('handoff'),
        at: z.iso.datetime(),
        from: z.string().regex(SHORT_ID).optional(),
        to: z.string().regex(SHORT_ID).optional(),
        /** The handoff note, under the profile's handoffs/. */
        note: z.string(),
      }),
    ]),
  ),
  /** The imported item it was started from (mesa open --from; CONTEXT.md, Import). */
  from: z
    .strictObject({
      source: z.enum(ITEM_SOURCES),
      id: z.string(),
      /** Its title when the session started, which the session's name is made from (autoName). */
      title: z.string().optional(),
    })
    .optional(),
  /**
   * The pull request it reviews (mesa prs start): its number, which review of it this is, whether
   * it leaves drafts or posts them, and the head commit it reviews, in the worktree on review/<pr>.
   */
  review: z
    .strictObject({
      pr: z.number().int().positive(),
      round: z.number().int().positive(),
      mode: z.enum(['drafts', 'post']),
      head: z.string().regex(/^[0-9a-f]{40,64}$/),
    })
    .optional(),
  /** The session it continues, which handed off to it (CONTEXT.md, Handoff). */
  handoffFrom: z.string().regex(SHORT_ID).optional(),
  /** Its parent, when the parent's own `mesa stop` ended it: its ended news then rides quietly. */
  stoppedBy: z.string().regex(SHORT_ID).optional(),
  /** The advisor it was started with, by id: its own or its project's; no id is none. */
  advisor: z
    .strictObject({
      from: z.enum(['session', 'project']),
      id: z.string().optional(),
      checks: z.array(z.enum(['plan', 'pull-request'])).optional(),
    })
    .optional(),
  resumedFrom: z.string().optional(),
  resumedBy: z.string().optional(),
  /**
   * Put to sleep at `at` (CONTEXT.md, Sleeping session): its agent quit to free its process, the
   * record kept as it was, until `mesa wake` resumes the conversation in the same session.
   */
  /** A chat the person closed sleeps `closed` until something wakes it (CONTEXT.md, Separate chat). */
  sleeping: z.strictObject({ at: z.string(), closed: z.literal(true).optional() }).optional(),
  /**
   * Its turn ended on a usage limit at `at` (CONTEXT.md, Limited session), and the limit resets
   * at `resets` when the agent said when; cleared at its next turn's end or prompt.
   */
  limited: z.strictObject({ at: z.string(), resets: z.string().optional() }).optional(),
  /**
   * A view switch under way since `at` (ADR-0029): its agent quits on purpose, so its SessionEnd
   * and pane-died signals leave it running, as a sleep's do; one switch at a time.
   */
  switching: z.strictObject({ at: z.string() }).optional(),
  /** Its share at Mesa's store (CONTEXT.md, Share), whose key is in the Keychain alone. */
  shared: z.strictObject({ id: z.string(), at: z.string(), expiresAt: z.string() }).optional(),
  /** The id of the share it started from; the share's key is kept nowhere. */
  fromShare: z.string().optional(),
  /** The session whose folder holds that share's files: this one, or the one it goes on from. */
  shareFiles: z.string().optional(),
});

export type SessionRecord = z.infer<typeof SessionRecordFields>;

export type NewSession = Omit<SessionRecord, 'id' | 'events'>;
/** What a review session reviews (mesa prs start). */
export type SessionReview = NonNullable<SessionRecord['review']>;
