import type { GitGraphCommit } from '@mesa/core';
import { useNow } from '@/lib/time/useNow';
import type { CommitMenu } from './actions/CommitMenuItems';
import { CommitRow } from './CommitRow';
import { GraphLines, laneColor, ROW, widthOf } from './graph/GraphLines';
import { graphLanes } from './graph/graphLanes';
import { PageEnd } from './PageEnd';
import type { usePages } from './usePages';

/** Commits newest first, on the lanes of the drawn graph (`graph`) or as a plain list, read on at its end. */
export function CommitList(props: {
  pages: ReturnType<typeof usePages>;
  graph: boolean;
  current?: string;
  menu: CommitMenu;
  onShow: (commit: GitGraphCommit) => void;
}) {
  const now = useNow();
  const { pages, current } = props;
  const { commits } = pages;
  const lanes = props.graph ? graphLanes(commits) : undefined;
  return (
    <>
      <div className="relative" style={{ height: commits.length * ROW }}>
        {lanes && <GraphLines commits={commits} lanes={lanes} current={current} />}
        <ul aria-label="Commits">
          {commits.map((commit, row) => (
            <li key={commit.oid}>
              <CommitRow
                commit={commit}
                current={commit.oid === current}
                now={now}
                color={laneColor(lanes?.rows[row]?.color ?? 0)}
                indent={lanes ? widthOf(lanes.columns) : 12}
                menu={props.menu}
                onShow={props.onShow}
              />
            </li>
          ))}
        </ul>
      </div>
      {pages.more && <PageEnd key={commits.length} failed={pages.failed} onNext={pages.next} />}
    </>
  );
}
