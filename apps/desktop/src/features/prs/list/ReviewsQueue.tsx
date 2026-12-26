import type { PrList, PrRow, PrSetupRow, TreeRow } from '@mesa/core';
import { type ReactNode, useRef } from 'react';
import { RetryState } from '@/components/status/RetryState';
import type { Place } from '@/features/files/tabs/places';
import { useScrollPlace } from '@/features/files/viewer/scrollPlace';
import { prKey } from '../prKey';
import { rowReview, sessionsBehind } from '../reviewSessions';
import { SessionFact } from '../SessionFact';
import { type Prs, useSharedPrs } from '../usePrs';
import { NextStepButton } from './next/NextStepButton';
import type { PrStep } from './next/nextStep';
import { ProjectNotices } from './ProjectNotices';
import { QueueBar } from './QueueBar';
import { QueueEmpty } from './QueueEmpty';
import { QueueSkeleton } from './QueueSkeleton';
import { QueueTable } from './QueueTable';
import { type QueueTab, queueGroups } from './queueGroups';
import { QueueRow } from './row/QueueRow';
import { useHeld } from './useHeld';
import { useQueueKeys } from './useQueueKeys';

/** What is looked at in the queue, kept by the screen while a pull request shows in its place. */
export type QueueLook = { tab: QueueTab; query: string };

/** What the queue takes from the screen, whichever pull requests it lists. */
export type QueueProps = {
  look: QueueLook;
  onLook: (look: QueueLook) => void;
  /** The project picker. */
  picker: ReactNode;
  /** The board's sessions, for the reviews among them. */
  sessions: readonly TreeRow[];
  /** The agent a project reviews with; undefined until it is read. */
  agentOf: (project: string) => string | null | undefined;
  /** Opens `pr` to do `step` there, or on its checks. */
  onOpen: (pr: PrRow, step: PrStep | 'checks') => void;
  onSetup: (row: PrSetupRow) => void;
};

/** How many projects have no answer, as their CLI is not ready or failed. */
const notRead = ({ blocked, problems }: PrList) => blocked.length + problems.length;

/**
 * The Reviews list as a queue: the pull requests by whose turn it is, each with why it is there and
 * one button for its next step, the first of Your turn filled.
 */
export function ReviewsQueue(
  props: QueueProps & {
    prs: Prs;
    /** Has the Everyone tab, which one project's list has. */
    everyone?: boolean;
    /** What stands between the head and the table. */
    children?: ReactNode;
  },
) {
  const { prs, look, onLook } = props;
  const { error, refresh } = prs.list;
  const { shown: data, waits, enter, leave, through } = useHeld(prs.list.data);
  const filter = useRef<HTMLInputElement>(null);
  // Put back by hand: the app's web view forgets the scroll of a hidden container-query box.
  const { scroller, keep } = useScrollPlace(useRef<Place | null>(null));
  useQueueKeys(scroller, filter);
  const shared = useSharedPrs();
  /** After a step here, for the counts and the list of every project too when this is one's. */
  const changed = () => {
    if (shared !== prs) void shared?.list.refresh();
    return through(refresh);
  };
  const { tabs, groups } = queueGroups(data?.prs ?? [], look.tab, look.query);
  return (
    <div className="flex h-full flex-col gap-3 pt-4">
      <div className="px-6">
        <QueueBar
          prs={prs}
          waits={waits}
          tabs={props.everyone ? tabs : tabs.filter(({ key }) => key !== 'everyone')}
          tab={look.tab}
          onTab={(tab) => onLook({ ...look, tab })}
          query={look.query}
          onQuery={(query) => onLook({ ...look, query })}
          filter={filter}
          picker={props.picker}
        />
      </div>
      <div
        ref={scroller}
        onScroll={keep}
        onPointerEnter={enter}
        onPointerLeave={leave}
        role="tabpanel"
        aria-label="Pull requests"
        data-testid="reviews-list"
        className="@container min-h-0 flex-1 overflow-y-auto px-6 pb-6"
      >
        {props.children}
        {!data && !error && <QueueSkeleton />}
        {!data && error && (
          <div className="grid h-4/5 min-h-64">
            <RetryState
              title="The pull requests could not be read"
              message={error.message}
              onRetry={refresh}
            />
          </div>
        )}
        {data && groups.length === 0 && (
          <QueueEmpty
            tab={look.tab}
            unread={!data.prs.length && !data.quiet.length && !data.missing && notRead(data) > 0}
            missing={data.missing !== undefined || data.problems.length > 0}
            query={look.query}
            onClear={() => onLook({ ...look, query: '' })}
          />
        )}
        {groups.length > 0 && (
          <QueueTable groups={groups}>
            {({ turn, prs: rows }) =>
              rows.map((pr, at) => {
                const review = rowReview(props.sessions, pr);
                const open = (step: PrStep | 'checks') => props.onOpen(pr, step);
                return (
                  <QueueRow
                    key={prKey(pr)}
                    pr={pr}
                    review={review}
                    session={
                      <SessionFact
                        sessions={sessionsBehind(props.sessions, pr)}
                        board={props.sessions}
                      />
                    }
                    onOpen={() => open('open')}
                    onChecks={() => open('checks')}
                  >
                    <NextStepButton
                      pr={pr}
                      review={review}
                      lead={turn === 'you' && at === 0}
                      agent={props.agentOf(pr.project)}
                      onOpen={open}
                      onChanged={changed}
                    />
                  </QueueRow>
                );
              })
            }
          </QueueTable>
        )}
        {data && (
          <ProjectNotices
            // An empty list says so once: the projects with nothing would say it again.
            list={groups.length > 0 ? data : { ...data, quiet: [] }}
            onSetup={props.onSetup}
          />
        )}
      </div>
    </div>
  );
}
