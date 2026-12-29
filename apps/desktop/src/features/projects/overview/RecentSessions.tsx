import type { ManagedRow, TreeRow } from '@mesa/core';
import {
  agentLabel,
  doingNow,
  exited,
  queued,
  sessionBranch,
  sessionTitle,
} from '@mesa/core/browser';
import { ChevronRight, GitBranch } from 'lucide-react';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { MenuRow } from '@/components/controls/MenuRow';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { AgoTime } from '@/components/figures/AgoTime';
import { CappedList } from '@/components/lists/CappedList';
import { Muted } from '@/components/text/Muted';
import { SessionAgentIcon } from '@/features/sessions/state/SessionAgentIcon';
import { FromProjectBadge } from './FromProjectBadge';
import { NativeHistory } from './NativeHistory';
import type { OverviewState } from './useOverviewState';

function historyEntry(session: TreeRow & ManagedRow) {
  const branch = sessionBranch(session);
  const at = session.endedAt ?? session.lastState.at;
  const agent = agentLabel(session.agent);
  const topic =
    branch &&
    !/^(main$|master$|session-)/.test(branch) &&
    branch.split('/').at(-1)?.replaceAll('-', ' ');
  const title = sessionTitle(
    session,
    session.from?.title ||
      session.taskTitle ||
      topic ||
      doingNow(session) ||
      `${agent} session · ${new Date(at).toLocaleString()}`,
  );
  const number = session.review?.pr ?? session.pr?.number;
  const pr = number && `#${number}`;
  return { session, branch, at, agent, title, pr };
}

/** The project's ended sessions, newest first, and its native history on request. */
export function RecentSessions(props: {
  project: string;
  sessions: readonly (TreeRow & ManagedRow)[];
  state: Pick<OverviewState, 'historyOpen' | 'setHistoryOpen'>;
  onSession: (id: string) => void;
}) {
  const { historyOpen, setHistoryOpen } = props.state;
  const [filter, setFilter] = useState('');
  const query = filter.trim().toLowerCase();
  const rows = props.sessions
    .filter((s) => exited(s) && !queued(s))
    .map(historyEntry)
    .filter(({ session, branch, title, pr, agent }) =>
      [title, branch, pr, agent, session.id].join(' ').toLowerCase().includes(query),
    )
    .sort((a, b) => b.at.localeCompare(a.at));
  return (
    <section className="space-y-3">
      <div className="flex items-center justify-between flex-wrap gap-3">
        <h2 className="font-semibold">Session history</h2>
        <div className="flex max-w-full flex-wrap items-center gap-3">
          {!historyOpen && (
            <FilterField
              label="Search history"
              placeholder="Search by title, branch or PR"
              value={filter}
              onChange={setFilter}
              className="sm:min-w-72"
            />
          )}
          <SegmentedControl
            label="Session source"
            options={[
              ['recent', 'Recent'],
              ['native', 'Native history'],
            ]}
            value={historyOpen ? 'native' : 'recent'}
            onChange={(mode) => setHistoryOpen(mode === 'native')}
          />
        </div>
      </div>
      {historyOpen ? (
        <NativeHistory key={props.project} project={props.project} onSession={props.onSession} />
      ) : !rows.length ? (
        <Muted>{query ? 'No matching sessions.' : 'No past sessions for this project yet.'}</Muted>
      ) : (
        <CappedList
          items={rows}
          cap={5}
          noun="sessions"
          className="divide-y border-y"
          render={({ session, agent, branch, pr, at, title }) => (
            <li key={session.id}>
              <MenuRow
                data-testid="project-recent-session"
                className="h-auto min-h-16 py-3 text-left"
                onClick={() => props.onSession(session.id)}
              >
                <SessionAgentIcon agent={session.agent} decorative className="size-5" />
                <span className="min-w-0 flex-1">
                  <span className="block truncate font-medium text-sm" title={title}>
                    {title}
                  </span>
                  <span className="mt-1 flex items-center gap-3 text-xs text-muted-foreground">
                    {agent}
                    {branch && (
                      <span className="flex min-w-0 items-center gap-1">
                        <GitBranch className="size-3 shrink-0" aria-hidden />
                        <span className="truncate">{branch}</span>
                      </span>
                    )}
                    {pr}
                    {session.lastState.state !== 'done' && (
                      <span className="text-state-failed">{session.lastState.state}</span>
                    )}
                    <FromProjectBadge session={session} project={props.project} />
                  </span>
                </span>
                <AgoTime at={at} />
                <ChevronRight aria-hidden className="size-4 text-muted-foreground" />
              </MenuRow>
            </li>
          )}
        />
      )}
    </section>
  );
}
