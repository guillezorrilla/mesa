import { ChartNoAxesColumn, GitCompareArrows, GitFork, RefreshCw } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import type { DiffLayout } from '../diff/GitDiffRows';
import { GitCommitGraph } from './GitCommitGraph';
import { GitCommitPanel } from './GitCommitPanel';
import { GitInsight } from './GitInsight';
import { useGitHistory } from './useGitHistory';

/** The Git tab's Graph view: the drawn commit graph, one commit's changes, and two-ref compare. */
export function GitHistory(props: {
  project: string;
  checkout?: string;
  /** The Status/Graph switch, first in the toolbar. */
  switcher: ReactNode;
  /** Toolbar buttons the Status view shares, before this view's own. */
  tools: ReactNode;
  layout: DiffLayout;
  /** The profile's diff text size in px, for the comparison's patch. */
  diffFontSize: number;
}) {
  const [panel, setPanel] = useState<'compare' | 'insight'>();
  const target = { project: props.project, checkout: props.checkout };
  const history = useGitHistory(target);
  const { branch, branches, graph, commits, base, head, shown } = history;
  const toggle = (name: 'compare' | 'insight') => setPanel(panel === name ? undefined : name);
  return (
    <>
      <div className="flex shrink-0 items-center gap-3 border-b px-3 py-2">
        {props.switcher}
        <div className="w-52 shrink-0">
          <NativeSelect
            aria-label="Graph branch"
            size="sm"
            className="bg-background dark:bg-background"
            value={branch}
            onChange={(event) => history.pickBranch(event.target.value)}
          >
            <NativeSelectOption value="">All branches</NativeSelectOption>
            {branches.data?.branches.map((row) => (
              <NativeSelectOption key={row.name} value={row.name}>
                {row.current ? `${row.name} (current)` : row.name}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </div>
        {graph.data && (
          <span className="shrink-0 text-xs text-muted-foreground" title="At most 100 commits">
            {graph.data.commits} {graph.data.commits === 1 ? 'commit' : 'commits'}
          </span>
        )}
        <span className="ml-auto flex items-center gap-1">
          {props.tools}
          <IconButton
            label="Compare refs"
            icon={GitCompareArrows}
            active={panel === 'compare'}
            onClick={() => toggle('compare')}
          />
          <IconButton
            label="Insights"
            icon={ChartNoAxesColumn}
            active={panel === 'insight'}
            onClick={() => toggle('insight')}
          />
          <IconButton
            label="Refresh"
            icon={RefreshCw}
            disabled={graph.busy}
            onClick={() => void Promise.all([graph.refresh(), branches.refresh()])}
          />
        </span>
      </div>
      {panel === 'compare' && (
        <form
          className="flex shrink-0 items-center gap-2 border-b px-3 py-2"
          onSubmit={(event) => {
            event.preventDefault();
            void history.compare(base, head);
          }}
        >
          <Input
            aria-label="Compare base"
            size="sm"
            className="flex-1 font-mono"
            value={base}
            onChange={(event) => history.setBase(event.target.value)}
            placeholder="Base ref"
          />
          <Input
            aria-label="Compare head"
            size="sm"
            className="flex-1 font-mono"
            value={head}
            onChange={(event) => history.setHead(event.target.value)}
            placeholder="Head ref or selected commit"
          />
          <Button type="submit" size="sm" disabled={!base.trim() || !head.trim()}>
            Compare
          </Button>
        </form>
      )}
      {panel === 'insight' && (
        <div className="max-h-[45%] shrink-0 overflow-y-auto border-b p-3">
          <GitInsight {...target} />
        </div>
      )}
      <section className="min-h-0 flex-1 overflow-y-auto" aria-label="Git graph">
        {commits.length > 0 && (
          <GitCommitGraph
            commits={commits}
            selected={shown?.commit?.oid}
            onSelect={history.select}
          />
        )}
        {graph.data && !commits.length && (
          <div className="grid h-full place-items-center text-center text-muted-foreground">
            <div className="space-y-2">
              <GitFork aria-hidden className="mx-auto size-10 opacity-40" />
              <p className="text-sm">No commits found.</p>
            </div>
          </div>
        )}
        {!graph.data && graph.busy && <Muted className="p-4">Loading commits...</Muted>}
      </section>
      {shown && (
        <GitCommitPanel
          key={`${shown.comparison.base}:${shown.comparison.head}`}
          {...shown}
          layout={props.layout}
          diffFontSize={props.diffFontSize}
          onClose={history.close}
        />
      )}
    </>
  );
}
