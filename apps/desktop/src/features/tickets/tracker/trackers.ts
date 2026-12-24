import type { ProviderId, SourceId } from '@mesa/core';
import type { LucideIcon } from 'lucide-react';
import type { ComponentType, ReactNode } from 'react';
import { SOURCE_MARKS } from '@/features/sources/sourceMarks';
import { ClickupSetupPanel } from '../clickup/ClickupSetupPanel';
import { ClickupStatus } from '../clickup/ClickupStatus';
import { ClickupTicketFields } from '../clickup/ClickupTicketFields';
import { FollowClickupDialog } from '../follow/clickup/FollowClickupDialog';
import { FollowRepoDialog } from '../follow/github/FollowRepoDialog';
import { FollowViewDialog } from '../follow/jira/FollowViewDialog';
import { FollowLinearDialog } from '../follow/linear/FollowLinearDialog';
import { GithubRepoGate } from '../github/GithubRepoGate';
import { GithubSettingsRow } from '../github/GithubSettingsRow';
import { GithubSetupPanel } from '../github/GithubSetupPanel';
import { GithubState } from '../github/GithubState';
import { GithubTicketFields } from '../github/GithubTicketFields';
import { JiraSetupPanel } from '../jira/JiraSetupPanel';
import { JiraTicketFields } from '../jira/JiraTicketFields';
import { LinearSetupPanel } from '../linear/LinearSetupPanel';
import { LinearTicketFields } from '../linear/LinearTicketFields';
import { CategoryStatus } from '../panel/CategoryStatus';
import type { PanelTicket, TicketFieldsProps } from '../panel/ticketFields';

/** What a tracker's Follow dialog gets. */
export type FollowDialogProps = {
  /** The project that follows the view; without one the view is only saved, for Tasks. */
  project?: string;
  /** The views the project follows already. */
  following: string[];
  /** With the view's name. */
  onFollowed: (view: string) => void;
  onCancel: () => void;
};

/** One tracker as Tasks and the Tickets tab show it, its panel fields over its own provider's panel read. */
type Tracker<K extends ProviderId> = {
  name: string;
  /** Its name in a sentence or a button, such as Switch to GitHub. */
  short: string;
  source: SourceId;
  sourceLabel: string;
  /** The first-run choice's line before its source is connected. */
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
  /** The tracker icon beside a ticket's id in the panel: not on Jira, which looks as before. */
  mark: boolean;
  /** A ticket takes several assignees, so Assign to me adds the person beside them. */
  several: boolean;
  /** Its tickets have an in-progress status a start can move them to (not GitHub's open or closed). */
  progress: boolean;
  /** The panel's name for the status row, and how it shows a ticket's status. */
  statusName: string;
  Status: ComponentType<{ ticket: PanelTicket }>;
  /** The tab before the project follows anything in it. */
  Setup: ComponentType<{ onFollow: () => void }>;
  /** Not connected shows a page with Connect, instead of Jira's banner over the views. */
  connectPage: boolean;
  /** Wraps the first-run choice's Use button once signed in: what it still needs first. */
  Gate?: ComponentType<{ project: string; children: ReactNode }>;
  /** More under the gear's tracker row. */
  Settings?: ComponentType<{ project: string }>;
  Follow: ComponentType<FollowDialogProps>;
  Fields: ComponentType<TicketFieldsProps<K>>;
};

/**
 * Each tracker Tasks and the Tickets tab show (CONTEXT.md, Ticket view, Tracker), keyed like core's ticket
 * providers: its name and words, the source it signs in with, its icon and tint, its setup and
 * Follow dialog, and how its panel shows a ticket. A new tracker is one row and its files.
 */
export const TRACKERS: { [K in ProviderId]: Tracker<K> } = {
  jira: {
    name: 'Jira',
    short: 'Jira',
    source: 'atlassian',
    sourceLabel: 'Atlassian',
    signIn: 'Sign in with your Atlassian account',
    ...SOURCE_MARKS.jira,
    unit: 'view',
    scopes: 'Jira projects',
    inside: 'Board or sprint',
    nouns: 'tickets',
    shortKey: (key) => key,
    mark: false,
    several: false,
    progress: true,
    statusName: 'Status',
    Status: CategoryStatus,
    Setup: JiraSetupPanel,
    connectPage: false,
    Follow: FollowViewDialog,
    Fields: JiraTicketFields,
  },
  github: {
    name: 'GitHub Issues',
    short: 'GitHub',
    source: 'github',
    sourceLabel: 'GitHub',
    signIn: 'Sign in, then pick the repos Mesa may read',
    ...SOURCE_MARKS.github,
    unit: 'repo',
    scopes: 'GitHub repos',
    nouns: 'issues',
    shortKey: (key) => key.slice(key.lastIndexOf('#')),
    mark: true,
    several: true,
    progress: false,
    statusName: 'State',
    Status: GithubState,
    Setup: GithubSetupPanel,
    connectPage: true,
    Gate: GithubRepoGate,
    Settings: GithubSettingsRow,
    Follow: FollowRepoDialog,
    Fields: GithubTicketFields,
  },
  clickup: {
    name: 'ClickUp',
    short: 'ClickUp',
    source: 'clickup',
    sourceLabel: 'ClickUp',
    signIn: 'Sign in with your ClickUp workspace',
    ...SOURCE_MARKS.clickup,
    unit: 'view',
    scopes: 'ClickUp Spaces',
    inside: 'Folder or List',
    nouns: 'tasks',
    shortKey: (key) => key,
    mark: true,
    several: true,
    progress: true,
    statusName: 'Status',
    Status: ClickupStatus,
    Setup: ClickupSetupPanel,
    connectPage: true,
    Follow: FollowClickupDialog,
    Fields: ClickupTicketFields,
  },
  linear: {
    name: 'Linear',
    short: 'Linear',
    source: 'linear',
    sourceLabel: 'Linear',
    signIn: 'Sign in with your Linear workspace',
    ...SOURCE_MARKS.linear,
    unit: 'view',
    scopes: 'Linear teams',
    inside: 'Cycle or project',
    nouns: 'issues',
    shortKey: (key) => key,
    mark: true,
    several: false,
    progress: true,
    statusName: 'Status',
    Status: CategoryStatus,
    Setup: LinearSetupPanel,
    connectPage: true,
    Follow: FollowLinearDialog,
    Fields: LinearTicketFields,
  },
};

/** Every tracker, in the order the first-run choice and the switch list them. */
export const TRACKER_IDS = Object.keys(TRACKERS) as ProviderId[];

/** The fields component of `provider`, over the panel read of any provider (it is that one's). */
export const fieldsOf = (provider: ProviderId) =>
  TRACKERS[provider].Fields as ComponentType<TicketFieldsProps<ProviderId>>;
