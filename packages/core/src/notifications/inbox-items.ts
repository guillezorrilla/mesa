import type { ReleaseNotes } from '../release/notes.js';
import type { SlackMissed } from '../slack/slack.js';
import type { Gate } from '../tasks/task-file.js';

/**
 * What fixes a Doctor notice, when one Mesa command does: `hooks update` runs `mesa hooks install`
 * over hooks Mesa installed once (#678).
 */
const INBOX_FIXES = ['hooks install', 'hooks update', 'vault init'] as const;
export type InboxFix = (typeof INBOX_FIXES)[number];

export type InboxItem = {
  id: string;
  session: string;
  at: string;
  kind:
    | 'input-required'
    | 'finished'
    | 'subagent'
    | 'doctor'
    | 'automation'
    | 'release'
    | 'gate'
    /** A coordinator allowed its worker's prompt (ADR-0003); kept read, for the person to review. */
    | 'coordinator'
    /** A plan limit reached `usage.limitWarnAt` percent, once per window (#1315). */
    | 'limit'
    /** A sweep removed a project's finished worktrees (`mesa worktrees sweep`); `detail` is their branches. */
    | 'cleanup'
    /** The profile's Company library has a new version; `detail` is what changed, from whom. */
    | 'library';
  /** It is of a muted bot: no banner, sound or phone push. */
  muted?: true;
  title: string;
  /**
   * What a session's notice calls it: its card's title (sessionTitle), else `Session <id>`. Read
   * each time, so a rename shows.
   */
  sessionTitle?: string;
  /** A Doctor notice's one-line explanation. */
  detail?: string;
  fix?: InboxFix;
  /** A release notice's notes, from the changelog Mesa ships. */
  notes?: ReleaseNotes;
  /** A gate notice's gate: its question and the options a person picks from (`mesa gates resolve`). */
  gate?: Pick<Gate, 'id' | 'options' | 'question'>;
  /**
   * Of Slack (ADR-0040): someone who may not ask, with a link to their channel and who to allow, or
   * the gaps in which mentions may have been lost.
   */
  slack?: { channel: string; allow?: string } | { missed: SlackMissed };
  /** A limit notice's percent used. */
  percent?: number;
  read: boolean;
  target:
    | { kind: 'session'; id: string }
    | { kind: 'doctor' }
    | { kind: 'automations' }
    | { kind: 'release'; version: string }
    | { kind: 'inbox' }
    | { kind: 'usage' };
};
