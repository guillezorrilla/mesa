import type {
  Board,
  ClickupDetail,
  ClickupSavedView,
  ClickupWorkspace,
  Filter,
  FollowedView,
  GithubDetail,
  GithubRepo,
  JiraField,
  JiraIssue,
  LinearCustomView,
  LinearCycle,
  LinearDetail,
  LinearProject,
  LinearTeam,
  ListedTicket,
  ProviderId,
  SourceId,
  Ticket,
  TicketActivity,
  TicketDefaults,
  TicketView,
  TrackerScopes,
  TrackerTickets,
  ViewInput,
  ViewQuery,
} from '@mesa/core';
import { command, commandWith, type Recorded } from '../spec';

/** A view of the profile, what it reads, and the projects that follow it. */
export type ListedView = TicketView & { describe: string; following: string[] };
type Follows = { project: string; following: string[] };
type SiteOf<T> = { site: { id: string; name: string } } & T;

/** One ticket whole, as its panel reads it: each provider's own fields, keyed by `provider`. */
export type TicketDetail = (
  | (JiraIssue & { provider: 'jira'; site: string })
  | (GithubDetail & { provider: 'github' })
  | (ClickupDetail & { provider: 'clickup' })
  | (LinearDetail & { provider: 'linear' })
) & {
  id: string;
  url: string;
  mine: boolean;
  sessions: { id: string; project: string }[];
};

/** Each field of a view's query, any provider's, as its flag; free text goes after `=`. */
const FLAGS: Record<string, { flag: string; joined?: true }> = {
  provider: { flag: 'provider' },
  board: { flag: 'board' },
  sprint: { flag: 'sprint' },
  filter: { flag: 'filter' },
  jql: { flag: 'jql', joined: true },
  repo: { flag: 'repo' },
  labels: { flag: 'label', joined: true },
  milestone: { flag: 'milestone' },
  list: { flag: 'list' },
  folder: { flag: 'folder' },
  space: { flag: 'space' },
  view: { flag: 'view' },
  workspace: { flag: 'workspace' },
  team: { flag: 'team' },
  cycle: { flag: 'cycle' },
  // A Linear project: GitHub's input names its repo, never a project.
  project: { flag: 'linear-project' },
  everyone: { flag: 'everyone' },
  showDone: { flag: 'show-done' },
};

/** The flags that name a view's query, as `mesa tickets views add` and `preview` take them. */
const viewFlags = (view: ViewQuery) =>
  Object.entries(view).flatMap(([field, value]) => {
    const known = FLAGS[field];
    if (!known || value === undefined || value === false) return [];
    if (value === true) return [`--${known.flag}`];
    const text = Array.isArray(value) ? value.join(',') : String(value);
    return known.joined ? [`--${known.flag}=${text}`] : [`--${known.flag}`, text];
  });

/** `--search q` when there is a query. */
const searchFlag = (search?: string) => (search?.trim() ? ['--search', search.trim()] : []);

/** A ticket by its id; its `site` (Atlassian's or a ClickUp Workspace) tells which when several connect. */
type OneTicket = { id: string; site?: string | undefined };
const oneTicket = ({ id, site }: OneTicket) => [...(site ? [`--site=${site}`] : []), '--', id];

/** A status a ticket can move to, in its tracker's words; its color where the tracker has one. */
export type TicketStatus = { name: string; category: Ticket['category']; color?: string };

/** The commands of the Tasks screen (CONTEXT.md, Ticket view). */
export const ticketsCommands = {
  'tickets.list': commandWith<
    { project: string },
    {
      project: string;
      /** The tracker the project tracks work in, null when it has none yet. */
      tracker: ProviderId | null;
      /** Its source, when it is not connected: connecting lists the views. */
      connect?: SourceId;
      prompt: string | null;
      projectPrompt: string | null;
      defaults: TicketDefaults;
      views: FollowedView[];
      tickets: Ticket[];
    }
  >(({ project }) => ['tickets', '--', project]),
  /** The open tickets of every tracker, a page of each; `after` is one tracker's `next`. */
  'tickets.all': commandWith<
    {
      tracker?: ProviderId;
      /** A scope's id. */
      scope?: string;
      /** A saved view's name, in place of a scope. */
      view?: string;
      withSession?: boolean;
      mine?: boolean;
      after?: string;
    },
    { trackers: TrackerTickets[]; tickets: ListedTicket[] }
  >(({ tracker, scope, view, withSession, mine, after }) => [
    'tickets',
    ...(tracker ? ['--tracker', tracker] : []),
    ...(scope ? [`--scope=${scope}`] : []),
    ...(view ? [`--view=${view}`] : []),
    ...(withSession ? ['--with-session'] : []),
    ...(mine ? ['--mine'] : []),
    ...(after ? [`--after=${after}`] : []),
  ]),
  /**
   * What `tickets.all` narrows to in each tracker, for the scope picker; with `within`, a scope's
   * id, what it holds: a Jira project's boards, a board's sprints, a Linear team's cycles and
   * projects, or a ClickUp Space's Folders and Lists.
   */
  'tickets.scopes': commandWith<
    { tracker?: ProviderId; within?: string; search?: string },
    { trackers: TrackerScopes[] }
  >(({ tracker, within, search }) => [
    'tickets',
    'scopes',
    ...(tracker ? ['--tracker', tracker] : []),
    ...(within ? [`--in=${within}`] : []),
    ...searchFlag(search),
  ]),
  'tickets.views': command<ListedView[]>('tickets', 'views'),
  'tickets.viewsAdd': commandWith<{ view: ViewInput }, TicketView & { describe: string }>(
    ({ view }) => ['tickets', 'views', 'add', ...viewFlags(view), '--', view.name],
  ),
  'tickets.viewsRename': commandWith<
    { name: string; to: string },
    TicketView & { describe: string }
  >(({ name, to }) => ['tickets', 'views', 'rename', '--', name, to]),
  /** Removes a view, and every project's follow of it. */
  'tickets.viewsRemove': commandWith<{ name: string }, TicketView>(({ name }) => [
    'tickets',
    'views',
    'remove',
    '--',
    name,
  ]),
  'tickets.preview': commandWith<
    { view: ViewQuery },
    {
      describe: string;
      jql: string | null;
      count: number;
      more: boolean;
      sprints?: string[];
      note?: string;
    }
  >(({ view }) => ['tickets', 'preview', ...viewFlags(view)]),
  /** One ticket whole, by its id (jira:LC-12, github:owner/repo#12). */
  'tickets.show': commandWith<OneTicket, TicketDetail>((ticket) => [
    'tickets',
    'show',
    ...oneTicket(ticket),
  ]),
  /** What changed on a ticket, newest first; `after` is a page's `next`. */
  'tickets.activity': commandWith<OneTicket & { after?: string }, TicketActivity>(
    ({ after, ...ticket }) => [
      'tickets',
      'activity',
      ...(after ? [`--after=${after}`] : []),
      ...oneTicket(ticket),
    ],
  ),
  'tickets.assign': commandWith<OneTicket, Recorded<{ key: string; assignee: string }>>(
    (ticket) => ['tickets', 'assign', ...oneTicket(ticket)],
  ),
  /** Moves a ticket still to do to its tracker's first in-progress status. */
  'tickets.progress': commandWith<
    OneTicket,
    Recorded<{ key: string; moved: boolean; status?: string }>
  >((ticket) => ['tickets', 'progress', ...oneTicket(ticket)]),
  /** The statuses a ticket can move to now, its own left out. */
  'tickets.statuses': commandWith<
    OneTicket,
    { key: string; status: string; statuses: TicketStatus[] }
  >((ticket) => ['tickets', 'statuses', ...oneTicket(ticket)]),
  'tickets.move': commandWith<
    OneTicket & { status: string },
    Recorded<{ key: string; moved: boolean; status: string }>
  >(({ status, ...ticket }) => ['tickets', 'move', ...oneTicket(ticket), status]),
  'tickets.comment': commandWith<OneTicket & { text: string }, Recorded<{ key: string }>>(
    ({ text, ...ticket }) => ['tickets', 'comment', ...oneTicket(ticket), text],
  ),
  /** Shows, or with `tracker` sets, where a project tracks work; its other views stay, unlisted. */
  'tickets.tracker': commandWith<
    { project: string; tracker?: ProviderId },
    { project: string; tracker: ProviderId | null }
  >(({ project, tracker }) => ['tickets', 'tracker', '--', project, ...(tracker ? [tracker] : [])]),
  /** The GitHub repos a view can follow, and where to give access to more. */
  'tickets.repos': command<{ repos: GithubRepo[]; install: string }>('tickets', 'repos'),
  /** A GitHub repo's labels and open milestones. */
  'tickets.repo': commandWith<
    { repo: string },
    {
      repo: string;
      labels: { name: string; color?: string }[];
      milestones: { number: number; title: string }[];
    }
  >(({ repo }) => ['tickets', 'repo', '--', repo]),
  /** ClickUp's Spaces, Folders and Lists in each connected Workspace, which a view follows. */
  'tickets.locations': command<{ workspaces: ClickupWorkspace[] }>('tickets', 'locations'),
  /** ClickUp's saved task views at Everything and in each Space. */
  'tickets.savedViews': command<{ views: ClickupSavedView[] }>('tickets', 'saved-views'),
  /** The Linear teams a view can follow the cycle of. */
  'tickets.teams': command<LinearTeam[]>('tickets', 'teams'),
  /** A Linear team's current and next cycles, open projects, and custom views of issues. */
  'tickets.team': commandWith<
    { team: string },
    {
      team: LinearTeam;
      cycles: { current?: LinearCycle; next?: LinearCycle };
      projects: LinearProject[];
      views: LinearCustomView[];
    }
  >(({ team }) => ['tickets', 'team', '--', team]),
  /** Says, or with `project` keeps, the project a ticket of `scope` last started in. */
  'tickets.lastProject': commandWith<
    { scope: string; project?: string },
    { scope: string; project: string | null }
  >(({ scope, project }) => [
    'tickets',
    'last-project',
    '--',
    scope,
    ...(project ? [project] : []),
  ]),
  /** Changes a project's defaults for a session on a ticket; an empty change only reads them. */
  'tickets.defaults': commandWith<
    { project: string; change: Partial<TicketDefaults> },
    TicketDefaults
  >(({ project, change }) => [
    'tickets',
    'defaults',
    ...(change.notes === undefined ? [] : ['--notes', change.notes ? 'on' : 'off']),
    ...(change.assign === undefined ? [] : ['--assign', change.assign ? 'on' : 'off']),
    ...(change.progress === undefined ? [] : ['--progress', change.progress ? 'on' : 'off']),
    ...(change.start ? ['--start', change.start] : []),
    ...(change.kind ? ['--as', change.kind] : []),
    '--',
    project,
  ]),
  'tickets.follow': commandWith<{ project: string; view: string }, Follows>(({ project, view }) => [
    'tickets',
    'follow',
    '--',
    project,
    view,
  ]),
  'tickets.unfollow': commandWith<{ project: string; view: string }, Follows>(
    ({ project, view }) => ['tickets', 'unfollow', '--', project, view],
  ),
  'tickets.prompt': commandWith<
    { name?: string; project?: string },
    { project: string | null; prompt: string | null }
  >(({ name, project }) => [
    'tickets',
    'prompt',
    ...(project ? ['--project', project] : []),
    ...(name ? ['--', name] : ['--clear']),
  ]),
  'tickets.boards': commandWith<{ search?: string }, SiteOf<{ boards: Board[] }>>(({ search }) => [
    'tickets',
    'boards',
    ...searchFlag(search),
  ]),
  'tickets.fields': command<SiteOf<{ fields: JiraField[]; shown: JiraField[] }>>(
    'tickets',
    'fields',
  ),
  'tickets.fieldsSet': commandWith<{ ids: string[] }, JiraField[]>(({ ids }) => [
    'tickets',
    'fields',
    'set',
    ...(ids.length ? ['--', ...ids] : ['--clear']),
  ]),
  'tickets.filters': commandWith<{ search?: string }, SiteOf<{ filters: Filter[] }>>(
    ({ search }) => ['tickets', 'filters', ...searchFlag(search)],
  ),
};
