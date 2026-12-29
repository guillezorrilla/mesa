import { GitBranch } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import type { FileTarget } from '@/features/files/tabs/tab';
import { CheckoutPicker } from '@/features/worktrees/CheckoutPicker';
import type { GitPlace } from '@/lib/window/workspaceView';
import { DiffBasePicker } from './branch/DiffBasePicker';
import { GitCompared } from './changes/GitCompared';
import { GitUncommitted } from './changes/GitUncommitted';
import { useGitChanges } from './changes/useGitChanges';
import type { OpenFile } from './diff/stack/DiffStack';
import { FileHistory } from './history/FileHistory';
import { GitHistory } from './history/GitHistory';

/** The project's Git tab: one checkout's changes, against its last commit or any other, and its history. */
export function GitTab(props: {
  project: string;
  /** What it opens on; without it, the changes of the project's main checkout. */
  at?: GitPlace;
  /** After this tab stages, unstages, commits or refreshes. */
  onChanged?: () => void;
  onOpenFile?: (file: FileTarget) => void;
}) {
  const { project, at, onOpenFile } = props;
  const [checkout, setCheckout] = useState(at?.checkout ?? '');
  const [view, setView] = useState<'changes' | 'history'>(
    at?.path || at?.commit ? 'history' : 'changes',
  );
  // The one file History is of; none: every commit.
  const [path, setPath] = useState(at?.path);
  // What the changes are compared with: the last commit, whose changes can be staged, or another.
  const [base, setBase] = useState('HEAD');
  // The commit History shows, kept while Changes is up.
  const [commit, setCommit] = useState(at?.commit);
  const target = { project, checkout: checkout || undefined };
  const git = useGitChanges(target, props.onChanged);
  const status = git.status.data;
  const count = status?.changes.length ?? 0;
  const openFile: OpenFile | undefined =
    onOpenFile &&
    (({ path, status, firstLine: line }) => {
      if (status !== 'D') onOpenFile({ path, line, checkout: target.checkout });
    });
  const bar = (
    <>
      <SegmentedControl
        label="Git view"
        options={[
          ['changes', count ? `Changes ${count}` : 'Changes'],
          ['history', 'History'],
        ]}
        value={view}
        onChange={setView}
      />
      {status && (view === 'history' || base !== 'HEAD') && (
        <span
          className="flex min-w-0 items-center gap-1.5 font-mono text-xs text-state-working"
          title={status.checkout.path}
        >
          <GitBranch aria-hidden className="size-4 shrink-0" />
          <span className="truncate">{status.branch ?? 'Detached HEAD'}</span>
        </span>
      )}
      <CheckoutPicker
        project={project}
        label="Checkout"
        value={checkout}
        onChange={(path) => {
          setCheckout(path);
          setBase('HEAD');
          setCommit(undefined);
          setPath(undefined);
        }}
      />
      {view === 'changes' && (
        <span className="shrink-0 text-xs text-muted-foreground">
          Compare with{' '}
          <DiffBasePicker key={checkout} {...target} head base={base} onPick={setBase} />
        </span>
      )}
    </>
  );
  return (
    <section
      className="flex h-[calc(100vh-13rem)] min-h-[30rem] flex-col overflow-hidden rounded-lg border bg-card/40"
      aria-label="Git status"
    >
      {view === 'history' && path ? (
        <FileHistory
          target={target}
          path={path}
          bar={bar}
          onOpenFile={openFile}
          onAll={(shown) => {
            setCommit(shown);
            setPath(undefined);
          }}
        />
      ) : view === 'history' ? (
        <GitHistory
          key={`history:${checkout}`}
          target={target}
          revision={git.revision}
          bar={bar}
          commit={commit}
          onCommit={setCommit}
          onOpenFile={openFile}
          onChanged={() => void git.changed()}
          onConflicts={() => {
            setBase('HEAD');
            setView('changes');
          }}
        />
      ) : base === 'HEAD' ? (
        <GitUncommitted
          key={`changes:${checkout}`}
          target={target}
          git={git}
          onHistory={(file) => {
            setPath(file);
            setCommit(undefined);
            setView('history');
          }}
          bar={bar}
          onOpenFile={openFile}
        />
      ) : (
        <GitCompared
          key={`compared:${checkout}:${base}`}
          target={target}
          base={base}
          bar={bar}
          onOpenFile={openFile}
        />
      )}
    </section>
  );
}
