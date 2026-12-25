import type { PrRow, PrSetupRow, TreeRow } from '@mesa/core';
import { type ReactNode, useRef } from 'react';
import { RetryAlert } from '@/components/status/RetryAlert';
import { prKey } from '../prKey';
import { rowReview } from '../reviewSessions';
import type { Prs } from '../usePrs';
import { NextStepButton } from './next/NextStepButton';
import { ProjectNotices } from './ProjectNotices';
import { QueueBar } from './QueueBar';
import { QueueEmpty } from './QueueEmpty';
import { QueueSkeleton } from './QueueSkeleton';
import { QueueTable } from './QueueTable';
import { type QueueTab, queueGroups } from './queueGroups';
import { QueueRow } from './row/QueueRow';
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
  onOpen: (pr: PrRow) => void;
  onSetup: (row: PrSetupRow) => void;
};

/**
 * The Reviews list as a queue: the pull requests by whose turn it is, each with why it is there and
 * one button for its next step, the first of Your turn filled.
 */
export function ReviewsQueue(
  props: QueueProps & {
    prs: Prs;
    /** What stands between the head and the table. */
    children?: ReactNode;
  },
) {
  const { prs, look, onLook } = props;
  const { data, error, refresh } = prs.list;
  const filter = useRef<HTMLInputElement>(null);
  const list = useQueueKeys(filter);
  const { tabs, groups } = queueGroups(data?.prs ?? [], look.tab, look.query);
  return (
    <div className="flex h-full flex-col gap-3 pt-4">
      <div className="px-6">
        <QueueBar
          prs={prs}
          tabs={tabs}
          tab={look.tab}
          onTab={(tab) => onLook({ ...look, tab })}
          query={look.query}
          onQuery={(query) => onLook({ ...look, query })}
          filter={filter}
          picker={props.picker}
        />
      </div>
      <div
        ref={list}
        role="tabpanel"
        aria-label="Pull requests"
        data-testid="reviews-list"
        className="@container min-h-0 flex-1 overflow-y-auto px-6 pb-6"
      >
        {props.children}
        {!data && !error && <QueueSkeleton />}
        {!data && error && (
          <RetryAlert
            title="The pull requests could not be read"
            message={error.message}
            onRetry={() => void refresh()}
          />
        )}
        {data && groups.length === 0 && (
          <QueueEmpty
            tab={look.tab}
            query={look.query}
            onClear={() => onLook({ ...look, query: '' })}
          />
        )}
        {groups.length > 0 && (
          <QueueTable groups={groups}>
            {({ turn, prs: rows }) =>
              rows.map((pr, at) => {
                const review = rowReview(props.sessions, pr);
                const open = () => props.onOpen(pr);
                return (
                  <QueueRow key={prKey(pr)} pr={pr} review={review} onOpen={open}>
                    <NextStepButton
                      pr={pr}
                      review={review}
                      lead={turn === 'you' && at === 0}
                      agent={props.agentOf(pr.project)}
                      onOpen={open}
                      onChanged={refresh}
                    />
                  </QueueRow>
                );
              })
            }
          </QueueTable>
        )}
        {data && <ProjectNotices list={data} onSetup={props.onSetup} />}
      </div>
    </div>
  );
}
