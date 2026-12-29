import { use } from 'react';
import { SessionDraftPanel } from '@/features/api/SessionDraftPanel';
import { useGitChanges } from '@/features/git/changes/useGitChanges';
import { GitColumn } from '@/features/git/column/GitColumn';
import { useGitColumn } from '@/features/git/column/useGitColumn';
import { useEvery } from '@/lib/time/useEvery';
import { SessionFilesContext } from '../files/sessionFiles';
import { PanelBody } from '../PanelBody';

/** The Git of the session's own checkout, each changed file opened beside the session. */
export function GitPanel(props: {
  session: string;
  project: string;
  checkout?: string;
  pr?: number;
  /** The file shown in the file area. */
  shown?: string;
  all?: { shortcut: string; show: () => void };
  onChecks: () => void;
}) {
  const { session, project, checkout, all } = props;
  const target = { project, checkout };
  const git = useGitChanges(target);
  const column = useGitColumn(target, git);
  useEvery(git.changed, 10_000);
  const files = use(SessionFilesContext);
  return (
    <PanelBody label="Session Git">
      <SessionDraftPanel
        session={session}
        project={project}
        checkout={checkout}
        changes={git.status.data?.changes ?? []}
        revision={git.revision}
      />
      <GitColumn
        target={target}
        column={column}
        pr={props.pr}
        shown={props.shown}
        all={all}
        onChecks={props.onChecks}
        onOpenFile={({ path, status, firstLine: line }, committed) => {
          // A deleted file is only in the diff.
          if (status === 'D') all?.show();
          // Against the last commit a committed file has no changes to show.
          else files?.open(session, { path, line, view: committed ? undefined : 'changes' });
        }}
      />
    </PanelBody>
  );
}
