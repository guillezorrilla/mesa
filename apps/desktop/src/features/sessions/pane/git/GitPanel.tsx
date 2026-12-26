import { use } from 'react';
import { GitColumn } from '@/features/git/column/GitColumn';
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
  const files = use(SessionFilesContext);
  return (
    <PanelBody label="Session Git">
      <GitColumn
        target={{ project, checkout }}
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
