import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import {
  ArrowUpDown,
  Columns2,
  FileText,
  GitBranch,
  GitFork,
  RefreshCw,
  Rows2,
  Search,
  Undo2,
} from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { CountPill } from '@/components/figures/CountPill';
import { ListPane } from '@/components/layout/ListPane';
import { said, warningOf } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { CheckoutPicker } from '@/features/worktrees/CheckoutPicker';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand, useRun } from '@/lib/calls/useCommand';
import { GitBranches } from './branch/GitBranches';
import { GitStashes } from './branch/GitStashes';
import { GitSyncPanel } from './branch/GitSyncPanel';
import { GitChangeList } from './changes/GitChangeList';
import { GitCommitBox } from './changes/GitCommitBox';
import { GitConflictBanner } from './changes/GitConflictBanner';
import { type DiscardRequest, GitDiscardDialog } from './changes/GitDiscardDialog';
import { type GitSelection, gitSections, isSelected, listOrder } from './changes/gitChanges';
import { useHookFix } from './changes/useHookFix';
import { GitDiffHeader } from './diff/GitDiffHeader';
import type { DiffLayout } from './diff/GitDiffRows';
import { GitDiffView } from './diff/GitDiffView';
import { GitHistory } from './history/GitHistory';

const VIEWS = [
  ['status', 'Status', FileText],
  ['graph', 'Graph', GitFork],
] as const;

/** Git changes for the registered checkout and session worktrees, as the project's Git tab. */
export function GitTab(props: {
  project: string;
  /** The checkout it opens on; the project's main one without it. */
  initialCheckout?: string;
  /** After this tab stages, unstages, commits or refreshes. */
  onChanged?: () => void;
}) {
  const [checkout, setCheckout] = useState(props.initialCheckout ?? '');
  const [view, setView] = useState<'status' | 'graph'>('status');
  const [selected, setSelected] = useState<GitSelection>();
  const [layout, setLayout] = useState<DiffLayout>('side-by-side');
  const [panel, setPanel] = useState<'stashes' | 'remote'>();
  const [filter, setFilter] = useState('');
  const [discarding, setDiscarding] = useState<DiscardRequest>();
  const [revision, setRevision] = useState(0);
  const run = useRun();
  const { acting, act } = useAct();
  const target = { project: props.project, checkout: checkout || undefined };
  const status = useCommand('git.status', target);
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const changed = async () => {
    await status.refresh();
    setRevision((last) => last + 1);
    props.onChanged?.();
  };
  const changeIndex = (action: 'stage' | 'unstage', paths: string[]) =>
    act(async () => {
      let result: Awaited<ReturnType<typeof run<'git.stage'>>>;
      // ponytail: one call per path; core takes only literal file paths, never the whole tree.
      for (const path of paths) {
        result = await run(action === 'stage' ? 'git.stage' : 'git.unstage', { ...target, path });
        if (!result) break;
      }
      await changed();
      if (!result) return undefined;
      return warningOf(result);
    });
  const call = useCall();
  const commitFailed = useHookFix(target, status.data?.hooks?.preCommit ?? false);
  const commit = async (message: string) => {
    let done = false;
    await act(async () => {
      const committed = await call('git.commit', { ...target, message });
      if (!committed.ok) {
        commitFailed(committed.error.message);
        return undefined;
      }
      const result = committed.data;
      done = true;
      await changed();
      return said(`Committed ${result.oid.slice(0, 7)}`, result);
    });
    return done;
  };
  const changes = status.data?.changes ?? [];
  const conflicted = changes.filter((change) => change.conflicted).length;
  const sections = gitSections(changes, filter);
  const order = listOrder(sections);
  const at = Math.max(
    0,
    order.findIndex((entry) => isSelected(entry, selected)),
  );
  const current = order[at];
  const select = (index: number) => {
    const entry = order[index];
    if (entry) setSelected({ path: entry.change.path, staged: entry.staged });
  };
  const togglePanel = (name: 'stashes' | 'remote') => setPanel(panel === name ? undefined : name);
  const switcher = (
    <div className="flex items-center gap-1 rounded-lg bg-background p-0.5">
      {VIEWS.map(([name, label, Icon]) => (
        <button
          key={name}
          type="button"
          aria-pressed={view === name}
          className="flex items-center gap-1.5 rounded-md px-3 py-1.5 text-sm text-muted-foreground hover:text-foreground aria-pressed:bg-card aria-pressed:text-foreground"
          onClick={() => setView(name)}
        >
          <Icon aria-hidden className="size-4" />
          {label}
          {name === 'status' && changes.length > 0 && <CountPill count={changes.length} />}
        </button>
      ))}
    </div>
  );
  const picker = (
    <CheckoutPicker
      project={props.project}
      label="Checkout"
      value={checkout}
      onChange={(path) => {
        setCheckout(path);
        setSelected(undefined);
      }}
    />
  );
  const tools = (
    <>
      <IconButton
        label={layout === 'inline' ? 'Side-by-side diff' : 'Inline diff'}
        icon={layout === 'inline' ? Columns2 : Rows2}
        onClick={() => setLayout(layout === 'inline' ? 'side-by-side' : 'inline')}
      />
    </>
  );
  return (
    <section
      className="flex h-[calc(100vh-13rem)] min-h-[30rem] flex-col overflow-hidden rounded-lg border bg-card/40"
      aria-label="Git status"
    >
      {view === 'graph' ? (
        <GitHistory
          key={`graph:${checkout}:${revision}`}
          {...target}
          switcher={
            <>
              {switcher}
              {picker}
            </>
          }
          tools={tools}
          layout={layout}
          diffFontSize={appearance.diffFontSize}
        />
      ) : (
        <>
          <div className="flex shrink-0 items-center gap-3 border-b px-3 py-2">
            {switcher}
            {status.data && (
              <span
                className="flex min-w-0 items-center gap-1.5 truncate font-mono text-sm text-state-working"
                title={status.data.checkout.path}
              >
                <GitBranch aria-hidden className="size-4 shrink-0" />
                {status.data.branch ?? 'Detached HEAD'}
              </span>
            )}
            {picker}
            <span className="ml-auto flex items-center gap-1">
              {tools}
              <IconButton
                label="Remote"
                icon={ArrowUpDown}
                active={panel === 'remote'}
                onClick={() => togglePanel('remote')}
              />
              <IconButton
                label="Refresh"
                icon={RefreshCw}
                disabled={status.busy}
                onClick={() => void changed()}
              />
            </span>
          </div>
          {status.data?.operation && conflicted > 0 && (
            <GitConflictBanner
              target={target}
              operation={status.data.operation}
              conflicted={conflicted}
            />
          )}
          <div className="flex min-h-0 flex-1">
            <ListPane label="Git changes" ownScroll className="bg-card">
              <div className="flex items-center gap-1 border-b p-2">
                <label className="flex min-w-0 flex-1 items-center gap-2 rounded-lg bg-background px-2.5 py-1.5">
                  <Search aria-hidden className="size-4 text-muted-foreground" />
                  <input
                    aria-label="Filter files"
                    className="min-w-0 flex-1 bg-transparent text-sm placeholder:text-muted-foreground focus:outline-none"
                    placeholder="Filter files..."
                    value={filter}
                    onChange={(event) => setFilter(event.target.value)}
                  />
                </label>
                <IconButton
                  label="Discard all"
                  icon={Undo2}
                  disabled={acting || !changes.length}
                  onClick={() => setDiscarding({ changes, all: true })}
                />
              </div>
              <section className="min-h-0 flex-1 overflow-y-auto" aria-label="Changed files">
                {!status.data && status.busy && (
                  <Muted className="p-4">Loading Git status...</Muted>
                )}
                <GitChangeList
                  sections={sections}
                  fontSize={appearance.fileTreeFontSize}
                  selected={current && { path: current.change.path, staged: current.staged }}
                  acting={acting}
                  onSelect={(entry) =>
                    setSelected({ path: entry.change.path, staged: entry.staged })
                  }
                  onIndex={(action, paths) => void changeIndex(action, paths)}
                  onDiscard={(change) => setDiscarding({ changes: [change], all: false })}
                />
                {status.data && !changes.length && (
                  <Muted className="p-4">Working tree clean.</Muted>
                )}
              </section>
              <GitCommitBox
                // A message generated for one checkout never lands in another's box.
                key={checkout}
                canCommit={sections.some((section) => section.title === 'Staged')}
                acting={acting}
                stashesOpen={panel === 'stashes'}
                onToggleStashes={() => togglePanel('stashes')}
                onCommit={commit}
                onGenerate={async () => (await run('git.message', target))?.message}
              />
            </ListPane>
            <section className="flex min-w-0 flex-1 flex-col" aria-label="Git diff">
              {panel && (
                <div className="shrink-0 border-b p-3">
                  {panel === 'stashes' ? (
                    <GitStashes
                      key={`stashes:${checkout}`}
                      {...target}
                      onChanged={() => void changed()}
                    />
                  ) : (
                    <GitSyncPanel
                      key={`sync:${checkout}:${revision}`}
                      {...target}
                      onChanged={() => void changed()}
                    />
                  )}
                </div>
              )}
              {current ? (
                <>
                  <GitDiffHeader
                    code={current.code}
                    path={
                      current.change.oldPath
                        ? `${current.change.oldPath} -> ${current.change.path}`
                        : current.change.path
                    }
                    at={at}
                    total={order.length}
                    onMove={(step) => select(at + step)}
                  />
                  <div className="min-h-0 flex-1 overflow-auto p-3">
                    <GitDiffView
                      key={`${checkout}:${current.change.path}:${current.staged}:${layout}:${revision}`}
                      {...target}
                      path={current.change.path}
                      staged={current.staged}
                      untracked={current.code === '?'}
                      onChanged={() => void changed()}
                      layout={layout}
                      fontSize={appearance.diffFontSize}
                    />
                  </div>
                </>
              ) : (
                status.data && (
                  <div className="grid flex-1 place-items-center text-sm text-muted-foreground">
                    {changes.length ? 'No changes match the filter.' : 'Nothing to commit.'}
                  </div>
                )
              )}
            </section>
          </div>
          {discarding && (
            <GitDiscardDialog
              {...target}
              request={discarding}
              onDone={async () => {
                setDiscarding(undefined);
                await changed();
              }}
              onCancel={() => setDiscarding(undefined)}
            />
          )}
          <GitBranches key={`branches:${checkout}`} {...target} onChanged={() => void changed()} />
        </>
      )}
    </section>
  );
}
