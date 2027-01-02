import type { Agent } from '../agents/names.js';
import type { AutomationRule, ListedAutomation } from '../automations/schema.js';
import type { AutomationRun } from '../automations/state.js';
import type { SessionRecord } from '../sessions/record/record.js';
import type { SourceId } from '../sources/sources.js';
import type { AdvisorCheck } from './advice.js';

// What `mesa bots` prints (ADR-0039), as the app reads it. The records, their rules and their
// checks are the CLI's: rust/mesa-core/src/bots/.

/** What a bot may do unasked, from the one that asks most. */
export type BotMode = 'ask' | 'read' | 'edits' | 'trust';

/** What a notice of a bot is about: a question or a permission, work that is done, or what failed. */
export type BotNotice = 'needs-you' | 'finished' | 'failed';

/** A bot's record with its settings' defaults filled in, as `mesa bots list` gives it. */
export type Bot = {
  id: string;
  /** Its slug, which names its note and its branch too. */
  name: string;
  /** `<animal>-<colour>`, one of `mesa bots avatars`. */
  avatar: string;
  agent: Agent;
  /** Where its chat runs; none in General. */
  project?: string;
  /** The others it works on. */
  otherProjects?: string[];
  /** Mesa refuses it a worker, a rule or a ticket change in any project but its own. */
  onlyProjects?: boolean;
  model?: string;
  effort?: string;
  permissionMode: BotMode;
  /** It leaves code work to workers; else it does it itself, in a worktree of its own. */
  usesWorkers: boolean;
  workerModel?: string;
  workerEffort?: string;
  /** How many workers at once; 0 is no limit. */
  maxWorkers: number;
  skills: string[];
  /** The apps its sessions start without, as their agents name them; `mesa bots apps` has them all. */
  appsOff?: { name: string }[];
  branchPrefix: string;
  /** What it may cost a week, estimated, before its scheduled work stops; 0 is no budget. */
  budgetUsdPerWeek: number;
  /** After how many days without a change an open item is marked stale; 0 is never. */
  staleDays: number;
  showInSessions: boolean;
  /** Its place among the pinned ones, which every list starts with. */
  pin?: number;
  /** Its notices stay unread in the Inbox with no banner, sound or phone push. */
  muted: boolean;
  /** The kinds of notices that make one while it is not muted. */
  notices: BotNotice[];
  /** The person lets it see how their other bots stand, in titles and states. */
  overview: boolean;
  /** The bots it may pass a request to, by id. */
  passTo: string[];
  /** The advisor it and its sessions ask and check with (CONTEXT.md, Advisor). */
  advisor?: string;
  /** What that advisor checks; both when it does not say. */
  advisorChecks?: AdvisorCheck[];
  /** How an Advisor settles decisions in the projects it advises. */
  advisorMode?: 'questions' | 'plans' | 'lead';
  /** Makes it a review advisor: the most changed lines it signs off by itself. */
  advisorLines?: number;
  /** Of an advisor, the projects it advises by itself: `this`, `all`, or their names. */
  advises?: string[];
  /** The projects it is the advisor of by `advises`, none having its own; `mesa bots list` only. */
  advising?: string[];
  /** Where it cannot be asked: `all`, or each place that is off. */
  asksOff?: string[];
  /** Who may ask it there beside the person: a login, or one of one place as `github:pebble`. */
  askers?: string[];
  /** Its worktree's branch, once made. */
  branch?: string;
  /** Since when a person has it paused (#1306). */
  paused?: { at: string };
  /** What it cost over the last 7 days, estimated; `mesa bots list` only. */
  cost7dUsd?: number | null;
  /** Its monitors that are on, by their rules' names; `mesa bots list` only. */
  monitors?: string[];
  /**
   * What of it waits on the person beside a prompt its sessions show, and the sessions that those
   * are about; `mesa bots list` only.
   */
  needsYou?: { count: number; sessions: string[] };
  /** The titles of its work items, to find it by; `mesa bots list` only. */
  items?: string[];
};

/** One bot with what its note says, as `mesa bots show` gives it. */
export type BotDetail = Bot & {
  home?: string | null;
  purpose: string;
  memory: string[];
  /** Its note's path in the vault. */
  note: string;
  goals: BotGoal[];
  /** What a pause holds back, oldest first. */
  waiting: BotWaiting[];
  /** What it waits for once, the next to end first. */
  waits: BotWait[];
  proactive: Record<BotPreset, BotProactive>;
  asks: BotAsks;
  /** Its rules and its presets', each with how it is doing. */
  rules: (ListedAutomation & BotRuns)[];
};

/** A bot's Heartbeat and its check-ins. */
export type BotPreset = NonNullable<AutomationRule['preset']>;

/** When a rule of a bot runs next, how its last run went and what it costs a week, estimated. */
export type BotRuns = {
  next: string | null;
  last: {
    status: AutomationRun['status'];
    at: string;
    reason: string | null;
    /** What a monitor's check recorded. */
    checked?: SessionRecord['checked'] | null;
  } | null;
  weeklyCost: { wakes: number; tokens: number; estimatedCostUsd: number | null } | null;
};
export type BotProactive = BotRuns & {
  on: boolean;
  every?: string | null;
  weekday?: string | null;
};

export type BotWaiting = { kind: 'message' | 'run'; text: string; from: string; since: string };

/** What a bot waits for once, a time or something on a pull request, then gets `note` as its prompt. */
export type BotWait = {
  id: string;
  for: 'time' | 'checks' | 'review' | 'comment' | 'closed';
  note: string;
  /** What it waits for, in words. */
  reason: string;
  /** When a wait for a time is over. */
  at?: string;
  pr?: number;
  url?: string;
  expiresAt?: string;
  /** The item it holds up, by its task's id and its number. */
  item?: string;
  number?: number;
  /** The session that made it; none when the person did. */
  session?: string;
  createdAt: string;
  /** How it ended and why the bot is not told yet, once it is over. */
  ended?: string;
  held?: string;
};

/** Where a bot can be asked, and what asks it there. */
export type BotAsks = {
  on: boolean;
  /** The label that asks it on a ticket, `bot:scout`. */
  label: string;
  /** What a comment that asks it starts with, `@mesa scout`. */
  mention: string;
  askers: string[];
  /** Those of its main project. */
  places: BotPlace[];
  /** Those each of its other projects uses. */
  others?: { project: string; places: BotPlace[] }[];
  /** Why nothing asks it anywhere, when that is so. */
  reason?: string;
};

/** What keeps tickets or pull requests from asking, and what puts it right. */
export type BotPlaceGap = {
  state:
    | 'needs-reconnect'
    | 'not-connected'
    | 'not-installed'
    | 'not-followed'
    | 'unavailable'
    | 'cannot';
  reason: string;
  /** The Source to connect, or the command that puts its CLI right. */
  connect?: SourceId;
  next?: string;
};

/** A Source or a forge, those the bot's project uses first. */
export type BotPlace = {
  place: 'jira' | 'github' | 'clickup' | 'linear' | 'bitbucket' | 'notion' | 'confluence';
  name: string;
  on: boolean;
  /** What it can be asked on there now; none while it cannot. */
  asks: ('tickets' | 'pull-requests')[];
  /** The askers that count there. */
  askers: string[];
  note?: string;
  /** Why the last look at it did not read everything. */
  problem?: string;
} & (
  | BotPlaceGap
  /** `gap` is what one of the two it is asked on still needs. */
  | { state: 'ready'; gap?: BotPlaceGap }
);

export type BotGoalState = 'active' | 'paused' | 'done';
export type BotMilestone = {
  id: string;
  text: string;
  state: BotGoalState;
  /** How the bot takes a reading of it. */
  measure: string;
  target?: string;
  readings: { at: string; value: string; note?: string }[];
};
export type BotGoal = {
  id: string;
  text: string;
  state: BotGoalState;
  /** None for a goal set before Mesa kept it. */
  createdAt?: string;
  milestones: BotMilestone[];
};

/** What `mesa bots set --check` says of a change: when each field applies, and which need a yes. */
export type BotCheck = {
  changes: { key: string; applies: 'now' | 'next-session'; unchanged?: string[] }[];
  /** Its rules for another project, which no longer run as it is kept to its own; once set. */
  stopped?: string[];
  widens: string[];
};

/** `mesa bots avatars`: `pick` is the one a new bot of the given name gets. */
export type BotAvatars = { animals: string[]; colors: string[]; ids: string[]; pick?: string };
