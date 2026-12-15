import type { StaleWorktree } from '@mesa/core';
import { formatBytes } from '@mesa/core/browser';
import { Folder } from 'lucide-react';
import { totalBytes } from '../finished/totals';
import { WorktreeList } from '../finished/WorktreeList';
import { CleanupRow } from './CleanupRow';

/** What the first sweep would remove in one project, with how many go and what that frees. */
export function CleanupProject(props: {
  project: string;
  rows: readonly StaleWorktree[];
  pinned: ReadonlySet<string>;
  onPin: (path: string) => void;
}) {
  const { project, rows, pinned } = props;
  const going = rows.filter((row) => !pinned.has(row.path));
  return (
    <section aria-label={project} className="space-y-2">
      <h3 className="flex items-center gap-2 text-sm font-medium">
        <Folder aria-hidden className="size-4 text-muted-foreground" />
        {project}
        <span className="ml-auto text-xs font-normal text-muted-foreground tabular-nums">
          {going.length < rows.length ? `${going.length} of ${rows.length}` : rows.length},{' '}
          {formatBytes(totalBytes(going))}
        </span>
      </h3>
      <WorktreeList>
        {rows.map((row) => (
          <CleanupRow
            key={row.path}
            row={row}
            pinned={pinned.has(row.path)}
            onPin={() => props.onPin(row.path)}
          />
        ))}
      </WorktreeList>
    </section>
  );
}
