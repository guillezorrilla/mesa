import type { ManagedRow } from '@mesa/core';
import {
  exited,
  GENERAL_PROJECT,
  isRun,
  queued,
  resumable,
  reviewable,
  stoppable,
  supportsAgentCapability,
  takesPrompt,
} from '@mesa/core/browser';
import {
  ExternalLink,
  Forward,
  GitBranch,
  GitFork,
  Link2,
  ListChecks,
  type LucideIcon,
  MessageSquare,
  Pencil,
  Play,
  RotateCcw,
  ScrollText,
  Send,
  Share2,
  Square,
  TerminalSquare,
  Trash2,
  Users,
} from 'lucide-react';
import { CHILD_START_HINT } from '@/features/sessions/start/useStartSession';
import type { OpenDialog } from '../dialogs/SessionDialogs';
import type { SessionCommands } from '../useSessionCommands';

export type SessionAction = {
  icon: LucideIcon;
  label: string;
  onSelect: () => void;
  /** Why it cannot be picked now, under its name. */
  blocked?: string;
  title?: string;
  danger?: boolean;
};

/** Why no bot can take the work of `row`, as `mesa bots send` says too. */
function keptFromBots(row: ManagedRow) {
  if (!row.worktree) return 'It shares its folder: only one in a worktree can go to a bot';
  if (row.additional) return 'It works in several projects';
  if (row.takenOver?.length) return 'Another session has its folder now';
}

/**
 * What a person can do with a managed session, in the groups its menu shows: go on, take it
 * elsewhere, start beside it, work with it, and keep or end it. One that cannot apply is left out;
 * one that something the person can change stands in the way of says what.
 */
export function sessionActions(props: {
  row: ManagedRow;
  commands: SessionCommands;
  /** Why it may not be shared, if it may not. */
  sharingOff?: string;
  /** There is a bot to send it to. */
  bots: boolean;
  checking: boolean;
  onCheck: () => void;
  onMessage: () => void;
  onDialog: (dialog: OpenDialog) => void;
}): SessionAction[][] {
  const { row, commands, onDialog } = props;
  const over = exited(row);
  const waits = queued(row);
  const project = row.project !== GENERAL_PROJECT;
  const agent = !isRun(row) && row.kind !== 'terminal';
  const forks =
    row.kind === 'interactive' &&
    !row.background &&
    row.agent !== 'terminal' &&
    supportsAgentCapability(row.agent, 'fork') &&
    // Its terminal has no fork.
    (row.agent !== 'antigravity' || row.view === 'structured') &&
    Boolean(row.agentSessionId);
  const family = row.children.length > 0;
  const groups: (SessionAction | false)[][] = [
    [
      resumable(row) &&
        !waits && {
          icon: RotateCcw,
          label: 'Resume',
          onSelect: () => commands.resume(row.id),
        },
      waits && { icon: Play, label: 'Start now', onSelect: () => commands.forceStart(row.id) },
    ],
    [
      reviewable(row) && {
        icon: Share2,
        label: 'Share',
        // One shared before can still be stopped.
        blocked: row.shared ? undefined : props.sharingOff,
        onSelect: () => onDialog({ kind: 'share', row }),
      },
      // A session across several projects forks only onto a branch of its own.
      forks &&
        !row.additional && {
          icon: GitFork,
          label: 'Fork',
          onSelect: () => commands.fork(row.id),
        },
      forks &&
        project && {
          icon: GitBranch,
          label: 'Fork into a new branch',
          onSelect: () => onDialog({ kind: 'fork', row }),
        },
      agent &&
        project &&
        !over && {
          icon: Forward,
          label: 'Hand off',
          blocked: row.goal ? undefined : 'It has no goal to hand off',
          onSelect: () => onDialog({ kind: 'handoff', row }),
        },
      props.bots &&
        agent &&
        row.agent !== 'terminal' &&
        project &&
        !row.bot &&
        !waits && {
          icon: Send,
          label: 'Send to bot',
          blocked: keptFromBots(row),
          onSelect: () => onDialog({ kind: 'bot', row }),
        },
    ],
    [
      project &&
        !over && {
          icon: Users,
          label: 'New worker',
          title: CHILD_START_HINT,
          onSelect: () => onDialog({ kind: 'worker', row }),
        },
      !over && {
        icon: TerminalSquare,
        label: 'New terminal here',
        onSelect: () => commands.openChildTerminal(row),
      },
      row.alive && {
        icon: ExternalLink,
        label: 'Open in terminal app',
        onSelect: () => commands.openTerminal(row.id),
      },
    ],
    [
      takesPrompt(row) && {
        icon: MessageSquare,
        label: 'Send a message',
        onSelect: props.onMessage,
      },
      project &&
        !isRun(row) && {
          icon: ListChecks,
          label: 'Run check',
          blocked: props.checking ? 'A check is running' : undefined,
          onSelect: props.onCheck,
        },
      {
        icon: Link2,
        label: 'Set dependency',
        onSelect: () => onDialog({ kind: 'dependency', row }),
      },
    ],
    [
      { icon: Pencil, label: 'Rename', onSelect: () => onDialog({ kind: 'rename', row }) },
      { icon: ScrollText, label: 'View log', onSelect: () => onDialog({ kind: 'log', row }) },
      stoppable(row) && {
        icon: Square,
        label: waits ? 'Cancel' : 'Stop',
        onSelect: () => commands.stop(row.id),
      },
      family && {
        icon: Square,
        label: 'Stop descendants',
        onSelect: () => onDialog({ kind: 'stop-descendants', row }),
      },
      // The app never forces a live session's window closed.
      over &&
        !waits && {
          icon: Trash2,
          label: 'Remove',
          danger: true,
          onSelect: () => onDialog({ kind: 'remove', row }),
        },
      family && {
        icon: Trash2,
        label: 'Remove descendants',
        danger: true,
        onSelect: () => onDialog({ kind: 'remove-descendants', row }),
      },
    ],
  ];
  return groups
    .map((group) => group.filter((action): action is SessionAction => action !== false))
    .filter((group) => group.length > 0);
}
