import type { AutomationRule } from '@mesa/core';
import {
  Activity,
  CircleCheck,
  CircleX,
  Clock,
  FileDiff,
  GitMerge,
  GitMergeConflict,
  GitPullRequest,
  type LucideIcon,
  MessageCircle,
  MessageSquareText,
  Tag,
  Ticket,
  UserCheck,
} from 'lucide-react';

/** What a person's rule starts on: `asked` and `once` are Mesa's own. */
export type When = Exclude<AutomationRule['when'], 'asked' | 'once'>;
export type PrEvent = NonNullable<AutomationRule['pr']>;

/** What starts a rule: its word, its mark and where it is read from. */
export const TRIGGERS: [When, string, LucideIcon, string?][] = [
  ['cron', 'Schedule', Clock],
  ['file', 'File changes', FileDiff],
  ['state', 'Session state', Activity],
  ['pr', 'Pull request', GitPullRequest, 'GitHub (gh) or Bitbucket (twg)'],
  ['ticket', 'New ticket', Ticket, "From the project's followed ticket views"],
];

/** An event whose effect shows only with time, so a rule can look at it again. */
export const landed = (pr: PrEvent) => pr === 'merged' || pr === 'released';

/** The pull request events a rule can start on, as core's rule schema names them. */
export const PR_EVENTS: [PrEvent, string, LucideIcon][] = [
  ['opened', 'Opened', GitPullRequest],
  ['check-failed', 'Check fails', CircleX],
  ['checks-passed', 'Checks pass', CircleCheck],
  ['review-asked', 'Your review is asked', UserCheck],
  ['review', 'Review', MessageSquareText],
  ['comment', 'Comment', MessageCircle],
  ['conflicted', 'Conflicts', GitMergeConflict],
  ['merged', 'Merged', GitMerge],
  ['released', 'Release or tag', Tag],
];
