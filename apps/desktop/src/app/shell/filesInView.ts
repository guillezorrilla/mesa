import type { TreeRow } from '@mesa/core';
import type { FilesPlace } from '@/features/files/quick/useFoundFiles';
import { checkoutOf, projectOf } from '@/features/sessions/pane/sidePanels';
import type { WorkspaceView } from '@/lib/window/workspaceView';

/** Whose files the palette offers: the project in view, or the selected session's worktree. */
export function filesInView(
  view: WorkspaceView,
  sessions: readonly TreeRow[],
): FilesPlace | undefined {
  if (view.kind === 'project') return { project: view.name };
  const row =
    view.kind === 'session' ? sessions.find((session) => session.id === view.id) : undefined;
  const project = row && projectOf(row);
  return project ? { project, checkout: checkoutOf(row) } : undefined;
}
