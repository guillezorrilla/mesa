import type { CloudFilters } from '../client/projects/logs';
import type { PrRef } from '../client/projects/prs';

/** The Logs tab's modes: error groups first, then entries, then a conversation. */
export type CloudMode = 'errors' | 'explorer';

export type WorkspaceView =
  | {
      kind:
        | 'sessions'
        | 'grid'
        | 'tasks'
        | 'doctor'
        | 'help'
        | 'about'
        | 'shortcuts'
        | 'preferences'
        | 'prompts'
        | 'backup'
        | 'automations'
        | 'onboarding'
        | 'company'
        | 'map'
        | 'office'
        | 'usage'
        | 'inbox';
    }
  | { kind: 'daily' }
  /** Every project's pull requests, with none picked. */
  | { kind: 'reviews' }
  /** Impact for the profile, one project, or with one session's card first and open. */
  | { kind: 'impact'; project?: string; session?: string }
  /** The Vault screen, searching `query` or with the item at `path` selected, when given. */
  | { kind: 'vault'; query?: string; path?: string }
  | {
      kind: 'project';
      name: string;
      tab?: 'tickets';
      file?: { checkout: string; path: string; line: number };
    }
  | { kind: 'session'; id: string }
  /** Connecting a project's PR provider (gh or twg), beside the Reviews list. */
  | { kind: 'prs-setup'; project: string }
  /** Cloud Logs in a mode, picked by `query`; Ask showing conversation `ask` when given. */
  | { kind: 'logs'; mode?: CloudMode; query?: CloudFilters; ask?: string; prompt?: string }
  /** One pull request's detail, beside the Reviews list. */
  | ({ kind: 'pr' } & PrRef);

/** The views Reviews shows: its list alone, one pull request, or a provider's setup. */
export type ReviewsView = Extract<WorkspaceView, { kind: 'reviews' | 'pr' | 'prs-setup' }>;

export const isReviews = (view: WorkspaceView): view is ReviewsView =>
  view.kind === 'reviews' || view.kind === 'pr' || view.kind === 'prs-setup';
