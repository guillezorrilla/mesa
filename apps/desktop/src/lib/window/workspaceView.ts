import type { GitGraphCommit } from '@mesa/core';
import type { CloudFilters } from '../client/projects/logs';
import type { PrRef } from '../client/projects/prs';

/** What the Logs screen lists: error groups, or entries. */
export type CloudMode = 'errors' | 'explorer';

/** What the Git tab opens on: a checkout, and in its history one file's commits or a commit. */
export type GitPlace = { checkout?: string; path?: string; commit?: GitGraphCommit };

/**
 * Where on a pull request to land: the first new answer to my comments, the first finding to decide
 * on, what changed since my review, its checks, or Finish review; else all its changes.
 */
export type PrLanding = 'answers' | 'decide' | 'changed' | 'checks' | 'finish';

/** A project page's tabs; `import` is the one named Context. */
export type ProjectTab = 'overview' | 'import' | 'git' | 'files' | 'settings';

export type WorkspaceView =
  | {
      kind:
        | 'sessions'
        | 'grid'
        | 'tasks'
        | 'doctor'
        | 'help'
        | 'shortcuts'
        | 'preferences'
        | 'prompts'
        | 'backup'
        | 'onboarding'
        | 'company'
        | 'office'
        | 'usage'
        | 'inbox';
    }
  /** What every bot waits for, or one item of a bot in its place, as a link opens it. */
  | { kind: 'needs-you'; item?: { bot: string; id: string } }
  /** The rules and runs of every project, or of one. */
  | { kind: 'automations'; project?: string }
  /** Every project's pull requests, or one's, with none picked. */
  | { kind: 'reviews'; project?: string }
  /** Impact for the profile, one project, or with one session's card first and open. */
  | { kind: 'impact'; project?: string; session?: string }
  /** The Vault screen, searching `query`, with the item at `path` selected, or on `project`'s, when given. */
  | { kind: 'vault'; query?: string; path?: string; project?: string }
  | {
      kind: 'project';
      name: string;
      tab?: ProjectTab;
      file?: { checkout?: string; path: string; line?: number };
      git?: GitPlace;
    }
  | { kind: 'session'; id: string }
  /** A chat of a group of bots, with its settings beside it when asked for. */
  | { kind: 'bot-group'; id: string; settings?: true }
  /** Connecting a project's PR provider (gh or twg), in the place of the Reviews list. */
  | { kind: 'prs-setup'; project: string }
  /** Cloud Logs in a mode, picked by `query`; Ask showing conversation `ask` when given. */
  | { kind: 'api' }
  | { kind: 'logs'; mode?: CloudMode; query?: CloudFilters; ask?: string; prompt?: string }
  /** One pull request's detail, in the place of the Reviews list. */
  | ({
      kind: 'pr';
      at?: PrLanding;
    } & PrRef);

/** The views Reviews shows: its list alone, one pull request, or a provider's setup. */
export type ReviewsView = Extract<WorkspaceView, { kind: 'reviews' | 'pr' | 'prs-setup' }>;

export const isReviews = (view: WorkspaceView): view is ReviewsView =>
  view.kind === 'reviews' || view.kind === 'pr' || view.kind === 'prs-setup';
