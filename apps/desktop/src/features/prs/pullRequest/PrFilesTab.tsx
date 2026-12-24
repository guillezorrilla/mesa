import type { DiffRow, PrDetail } from '@mesa/core';
import { Stat } from '@/components/figures/Stat';
import { Muted } from '@/components/text/Muted';
import { diffFiles } from '@/features/git/diff/diffFiles';
import { DiffViewMenu } from '@/features/git/diff/look/DiffViewMenu';
import { useDiffLook } from '@/features/git/diff/look/useDiffLook';
import { DiffStack } from '@/features/git/diff/stack/DiffStack';
import { DiffSteps } from '@/features/git/diff/stack/DiffSteps';
import { ListToggle } from '@/features/git/diff/stack/ListToggles';
import { StackFileList } from '@/features/git/diff/stack/StackFileList';
import { useDiffStack } from '@/features/git/diff/stack/useDiffStack';
import { useCommand } from '@/lib/calls/useCommand';

/**
 * The PR's changed files as one diff, as the session's changes panel shows them. The patch is read
 * when the tab opens; until it arrives, or when it cannot be read, the files show with their line
 * counts.
 */
export function PrFilesTab(props: { pr: PrDetail }) {
  const { pr } = props;
  const diff = useCommand('prs.diff', { project: pr.project, number: pr.number });
  if (!pr.files.length) return <Muted className="py-4">No changed files.</Muted>;
  const rows = diff.data?.rows ?? [];
  if (rows.length) return <PrDiff rows={rows} place={`pr:${pr.project}:${pr.number}`} />;
  return (
    <>
      <Muted className="py-3">
        {diff.error
          ? `Could not read the changes: ${diff.error.message}`
          : diff.data
            ? 'No diff to show for these files.'
            : 'Reading the changes...'}
      </Muted>
      {pr.files.map((f) => (
        <div
          key={f.path}
          className="grid grid-cols-[1fr_auto] gap-4 border-b py-2 font-mono text-xs last:border-b-0"
        >
          <span className="truncate">{f.path}</span>
          <Stat added={f.additions} removed={f.deletions} />
        </div>
      ))}
    </>
  );
}

function PrDiff(props: { rows: DiffRow[]; place: string }) {
  const { look, change } = useDiffLook();
  const stack = useDiffStack(diffFiles(props.rows), props.place);
  const { room } = stack;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: its keys walk the diff from any control inside.
    <div onKeyDown={stack.onKeyDown} className="space-y-2 pt-2">
      <div className="flex items-center justify-end gap-1">
        <DiffSteps stack={stack} />
        <ListToggle stack={stack} />
        <DiffViewMenu look={look} layout="inline" onChange={change} fixed />
      </div>
      <div
        ref={room}
        className="relative flex h-[70vh] min-h-80 overflow-hidden rounded-md border bg-card"
      >
        <StackFileList stack={stack} />
        <DiffStack
          stack={stack}
          // The patch is GitHub's own, read once: neither of these can ask for another.
          look={{ ...look, collapse: true, ignoreSpace: false }}
          layout="inline"
        />
      </div>
    </div>
  );
}
