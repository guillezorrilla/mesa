import type { ProjectRow } from '@mesa/core';
import { JoinLibraryDialog } from '@/features/library/joining/JoinLibraryDialog';
import { CloneProjectDialog } from '@/features/projects/add/CloneProjectDialog';
import { ProjectAddDialog } from '@/features/projects/add/ProjectAddDialog';
import { SharedSessionDialog } from '@/features/sessions/share/opening/SharedSessionDialog';
import type { CommandState } from '@/lib/calls/useCommand';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { WorkspaceDialogsState } from './useWorkspaceDialogs';

/** Draws the dialogs that bring something in: a clone, a shared session, a library, a project. */
export function WorkspaceDialogs(props: {
  dialogs: WorkspaceDialogsState;
  projects: CommandState<ProjectRow[]>;
  navigate: (view: WorkspaceView) => void;
  navigateLatest: (view: WorkspaceView) => void;
}) {
  const { dialogs, projects, navigate, navigateLatest } = props;
  const { cloneLink, shareLink, invitation, projectAdd } = dialogs;
  return (
    <>
      {cloneLink && (
        <CloneProjectDialog
          key={cloneLink.request}
          url={cloneLink.url}
          onCancel={dialogs.closeClone}
          onCloned={async (name) => {
            await projects.refresh();
            navigate({ kind: 'project', name });
          }}
        />
      )}
      {shareLink !== undefined && (
        <SharedSessionDialog
          link={shareLink}
          projects={projects.data}
          onCloned={projects.refresh}
          onCancel={dialogs.closeShare}
          onReview={
            dialogs.reviewRequest &&
            ((json) => {
              dialogs.reviewRequest?.(json);
              navigateLatest({ kind: 'api' });
            })
          }
          onOpened={(id) => {
            dialogs.closeShare();
            navigateLatest({ kind: 'session', id });
          }}
        />
      )}
      {invitation !== undefined && (
        <JoinLibraryDialog
          invitation={invitation}
          onCancel={dialogs.closeInvitation}
          onJoined={dialogs.closeInvitation}
        />
      )}
      {projectAdd && (
        <ProjectAddDialog
          request={projectAdd}
          onCancel={dialogs.closeProjectAdd}
          onRegistered={projects.refresh}
        />
      )}
    </>
  );
}
