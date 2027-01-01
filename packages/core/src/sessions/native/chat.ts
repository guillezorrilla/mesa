import type { PlanUsage } from '../../agents/claude/plan-usage.js';
import type { ItemActivity } from '../../tasks/task-file.js';
import type { ChatFileEdit } from './file-edits.js';

/**
 * One message of a session's chat: the agent's reply, the person's prompt, or a slash command the
 * person ran (`text` the command as typed, `output` what it printed, colours kept, `error` when to
 * stderr); its source as its id.
 */
export type ChatMessage = {
  /** Only while the host has text deltas without a completed message. */
  streaming?: true;
  /** The prompt id shared by a turn. Older clients and shared conversations omit it. */
  turnId?: string;
  /** On the first item of the turn that runs: when it started. */
  turnStartedAt?: string;
  /** Only present for a completed native turn that supports a bounded fork. */
  forkPoint?: string;
  sendId?: string;
  footer?: {
    model?: string;
    elapsedMs?: number;
    error?: string;
    resetsAt?: string;
    repeated?: number;
    usage?: {
      inputTokens?: number;
      outputTokens?: number;
      cacheReadTokens?: number;
      cacheCreationTokens?: number;
      cachedInputTokens?: number;
      reasoningOutputTokens?: number;
    };
  };
  id: string;
  at: string | null;
  text: string;
  from: 'agent' | 'you' | 'command';
  output?: string;
  error?: true;
  /** A `/usage` command's reply read as a report, when it names a limit. */
  usage?: PlanUsage;
  /** A news prompt's Child reports, read back by Rust (reports/prompt.rs read_prompt); none for any other message. */
  reports?: ChildReport[];
};

/** One Child report a news prompt carried: its kind, who sent it (none for a gate), its words, and a question's id. */
export type ChildReport = {
  kind: 'done' | 'failed' | 'blocked' | 'question' | 'waiting' | 'ended' | 'finished' | 'gate';
  child?: string;
  childName?: string;
  text: string;
  question?: string;
};

/** One step of a run as its list shows it: a line, whether it is still going or failed, and the workers it started. */
export type ChatStepLine = {
  kind?: string;
  name?: string;
  target?: string;
  /** The file of a read or an edit as its agent named it, to open; `target` is how it shows. */
  file?: string;
  /** What a command is for, as its agent described it; none when it did not. */
  purpose?: string;
  input?: string;
  output?: string;
  thinking?: string;
  plan?: { text: string; status: 'pending' | 'in_progress' | 'completed' }[];
  /** Id of the first consecutive edit of this file. */
  editGroup?: string;
  hunk?: string[];
  added?: number;
  removed?: number;
  /** Shown even with the run folded. */
  visible?: true;
  startedAt?: string;
  elapsedMs?: number;
  showElapsed?: true;
  /** Epoch milliseconds at which a running step shows its timer or quiet notice. */
  elapsedAt?: number;
  quietAt?: number;
  id: string;
  line: string;
  status: string;
  /** A Code Mode script: `line` is what it set out to do, and the steps after it what it did. */
  script?: true;
  /** The ids of the workers a `mesa worker` call started, read from what it printed; none for another step. */
  workers?: string[];
};

/**
 * What the agent did between two replies (#1171): its steps in time order and `text`, their
 * sentence ("Read 3 files, ran 2 commands"). Its id is its first step's.
 */
export type ChatRun = {
  turnId?: string;
  turnStartedAt?: string;
  id: string;
  at: string | null;
  text: string;
  from: 'steps';
  steps: ChatStepLine[];
  /** The files the run's edits changed, each once with its lines summed, in first-edit order; none when it edited none. */
  edits?: ChatFileEdit[];
};

/** A message or a run of steps, as the chat lists them. */
export type ChatItem = ChatMessage | ChatRun;

/** What happened between the messages of a bot's Home chat: to one of its items, or a run of a rule that asked it. */
export type ChatActivity =
  | (ItemActivity & {
      id: string;
      item: { id: string; number: number; title: string };
      workerName?: string;
    })
  | {
      id: string;
      at: string;
      kind: 'run';
      /** Scheduled, File, Session, or the forge or tracker it came from. */
      source: string;
      rule: string;
      event?: string;
      preset?: string;
      url?: string;
    };

export type ChatAttachment = {
  name: string;
  path: string;
  session: string;
  profile: string;
  revision?: string | null;
};
export type ChatQueued = {
  id: string;
  text: string;
  files: ChatAttachment[];
  editing?: boolean;
  error?: string;
};

/** A session's chat as `mesa chat` prints it: oldest first, how many, and whether older replies exist. */
export type SessionChat = {
  profile?: string;
  delivery?: 'steer' | 'midTurn' | 'next';
  queue?: ChatQueued[];
  messages: ChatItem[];
  count: number;
  more: boolean;
  /** Why the session's transcript cannot be read yet (sessionResponses), none when it can. */
  unavailable?: string;
  /** The prompt a Structured Claude session's agent predicts the person sends next, until one is sent. */
  suggestion?: string;
  /** Oldest first, for a bot's Home only. */
  activity?: ChatActivity[];
};
