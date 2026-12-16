import type { PlanUsage } from '../../agents/claude/plan-usage.js';
import type { ItemActivity } from '../../tasks/task-file.js';
import type { ChatFileEdit } from './file-edits.js';

/**
 * One message of a session's chat: the agent's reply, the person's prompt, or a slash command the
 * person ran (`text` the command as typed, `output` what it printed, colours kept, `error` when to
 * stderr); its revision as its id.
 */
export type ChatMessage = {
  id: string;
  at: string | null;
  text: string;
  from: 'agent' | 'you' | 'command';
  output?: string;
  error?: true;
  /** A `/usage` command's reply read as a report, when it names a limit. */
  usage?: PlanUsage;
  /** A news prompt's Child reports, read back by Rust (reports/delivery.rs read_prompt); none for any other message. */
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

/** A session's chat as `mesa chat` prints it: oldest first, how many, and whether older replies exist. */
export type SessionChat = {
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
