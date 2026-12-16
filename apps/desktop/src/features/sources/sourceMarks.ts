import type { BotPlace, SourceId } from '@mesa/core';
import {
  BookOpen,
  CircleDot,
  FileText,
  Gauge,
  GitPullRequest,
  Hash,
  ListChecks,
  type LucideIcon,
  SquareKanban,
} from 'lucide-react';

type Mark = { icon: LucideIcon; tint: string };

const jira: Mark = { icon: SquareKanban, tint: 'text-state-working' };

/** The icon and tint of each Source and forge, the same wherever the app shows it. */
export const SOURCE_MARKS: Record<SourceId | BotPlace['place'] | 'slack', Mark> = {
  atlassian: jira,
  jira,
  confluence: { icon: BookOpen, tint: 'text-state-working' },
  github: { icon: CircleDot, tint: 'text-tracker-github' },
  clickup: { icon: ListChecks, tint: 'text-tracker-clickup' },
  linear: { icon: Gauge, tint: 'text-tracker-linear' },
  notion: { icon: FileText, tint: 'text-foreground' },
  slack: { icon: Hash, tint: 'text-foreground' },
  bitbucket: { icon: GitPullRequest, tint: 'text-state-working' },
};
