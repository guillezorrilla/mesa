import type { ProviderId, SourceId } from '@mesa/core';
import type { LucideIcon } from 'lucide-react';
import type { ComponentType } from 'react';
import { SOURCE_MARKS } from '@/features/sources/sourceMarks';
import { ClickupTicketFields } from '../clickup/ClickupTicketFields';
import { FollowClickupDialog } from '../follow/clickup/FollowClickupDialog';
import { FollowRepoDialog } from '../follow/github/FollowRepoDialog';
import { FollowViewDialog } from '../follow/jira/FollowViewDialog';
import { FollowLinearDialog } from '../follow/linear/FollowLinearDialog';
import { GithubSettingsRow } from '../github/GithubSettingsRow';
import { GithubTicketFields } from '../github/GithubTicketFields';
import { JiraTicketFields } from '../jira/JiraTicketFields';
import { LinearTicketFields } from '../linear/LinearTicketFields';
import type { TicketFieldsProps } from '../panel/ticketFields';

/** What a tracker's Follow dialog, which makes a saved view, gets. */
export type FollowDialogProps = {
  /** With the view's name. */
  onFollowed: (view: string) => void;
  onCancel: () => void;
};

/** One tracker as Tasks shows it, its panel fields over its own provider's panel read. */
type Tracker<K extends ProviderId> = {
  name: string;
  /** Its name in a sentence or a button, such as Switch to GitHub. */
  short: string;
  source: SourceId;
  /** What Tasks says before its source is connected. */
  signIn: string;
  icon: LucideIcon;
  tint: string;
  /** What a project follows, in the tool's words: a view (Jira) or a repo (GitHub). */
  unit: 'view' | 'repo';
  /** What its tickets are kept in (CONTEXT.md, Tracker scope), such as Jira projects. */
  scopes: string;
  /** What one of those is narrowed to; none for a repo. */
  inside?: string;
  /** What it calls its items. */
  nouns: string;
  /** A ticket's key as the list and the panel show it. */
  shortKey: (key: string) => string;
  /** A ticket takes several assignees, so Assign to me adds the person beside them. */
  several: boolean;
  /** Its tickets have an in-progress status a start can move them to (not GitHub's open or closed). */
  progress: boolean;
  /** More under the ticket settings' tracker row. */
  Settings?: ComponentType<{ project: string }>;
  Follow: ComponentType<FollowDialogProps>;
  Fields: ComponentType<TicketFieldsProps<K>>;
};

/**
 * Each tracker Tasks shows (CONTEXT.md, Ticket view, Tracker), keyed like core's ticket providers:
 * its name and words, the source it signs in with, its icon and tint, its Follow dialog, and how
 * its panel shows a ticket. A new tracker is one row and its files.
 */
export const TRACKERS: { [K in ProviderId]: Tracker<K> } = {
  jira: {
    name: 'Jira',
    short: 'Jira',
    source: 'atlassian',
    signIn: 'Sign in with your Atlassian account',
    ...SOURCE_MARKS.jira,
    unit: 'view',
    scopes: 'Jira projects',
    inside: 'Board or sprint',
    nouns: 'tickets',
    shortKey: (key) => key,
    several: false,
    progress: true,
    Follow: FollowViewDialog,
    Fields: JiraTicketFields,
  },
  github: {
    name: 'GitHub Issues',
    short: 'GitHub',
    source: 'github',
    signIn: 'Sign in, then pick the repos Mesa may read',
    ...SOURCE_MARKS.github,
    unit: 'repo',
    scopes: 'GitHub repos',
    nouns: 'issues',
    shortKey: (key) => key.slice(key.lastIndexOf('#')),
    several: true,
    progress: false,
    Settings: GithubSettingsRow,
    Follow: FollowRepoDialog,
    Fields: GithubTicketFields,
  },
  clickup: {
    name: 'ClickUp',
    short: 'ClickUp',
    source: 'clickup',
    signIn: 'Sign in with your ClickUp workspace',
    ...SOURCE_MARKS.clickup,
    unit: 'view',
    scopes: 'ClickUp Spaces',
    inside: 'Folder or List',
    nouns: 'tasks',
    shortKey: (key) => key,
    several: true,
    progress: true,
    Follow: FollowClickupDialog,
    Fields: ClickupTicketFields,
  },
  linear: {
    name: 'Linear',
    short: 'Linear',
    source: 'linear',
    signIn: 'Sign in with your Linear workspace',
    ...SOURCE_MARKS.linear,
    unit: 'view',
    scopes: 'Linear teams',
    inside: 'Cycle or project',
    nouns: 'issues',
    shortKey: (key) => key,
    several: false,
    progress: true,
    Follow: FollowLinearDialog,
    Fields: LinearTicketFields,
  },
};

/** Every tracker, in the order Tasks and the switch list them. */
export const TRACKER_IDS = Object.keys(TRACKERS) as ProviderId[];

/** The fields component of `provider`, over the panel read of any provider (it is that one's). */
export const fieldsOf = (provider: ProviderId) =>
  TRACKERS[provider].Fields as ComponentType<TicketFieldsProps<ProviderId>>;
