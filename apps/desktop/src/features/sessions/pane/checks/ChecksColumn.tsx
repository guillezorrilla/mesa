import { use } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Button } from '@/components/ui/button';
import { Checks } from '@/features/prs/checks/Checks';
import { useChecks } from '@/features/prs/checks/useChecks';
import { PutOnGitHub } from '@/features/prs/setup/PutOnGitHub';
import { useNoOrigin } from '@/features/prs/setup/useNoOrigin';
import { useNavigate } from '@/lib/window/useNavigate';
import { SessionFilesContext } from '../files/sessionFiles';
import { PanelBody } from '../PanelBody';

type Of = { session: string; project: string; branch: string };

/** The pull request of the session's branch: its checks and comments, or the way to have one. */
export function ChecksColumn(props: Of) {
  const noOrigin = useNoOrigin(props.project);
  return (
    <PanelBody label="Pull request checks">
      {noOrigin ? (
        <CenteredState
          message={`${props.project} is only on this Mac, so it has no pull requests.`}
          action={<PutOnGitHub project={props.project} shape="button" />}
        />
      ) : (
        <BranchChecks key={`${props.project} ${props.branch}`} {...props} />
      )}
    </PanelBody>
  );
}

function BranchChecks({ session, project, branch }: Of) {
  const { data, error, busy, refresh } = useChecks(project, branch);
  const files = use(SessionFilesContext);
  const navigate = useNavigate();
  if (!data)
    return error ? (
      <RetryAlert
        className="m-3 w-auto"
        title="The pull request could not be read"
        message={error.message}
        onRetry={() => void refresh()}
      >
        {navigate && (
          <Button size="sm" onClick={() => navigate({ kind: 'prs-setup', project })}>
            Set up pull requests
          </Button>
        )}
      </RetryAlert>
    ) : (
      <CenteredState message="Reading the pull request..." />
    );
  if (!data.pr)
    return <CenteredState message="No pull request yet. Its checks and comments show here." />;
  return (
    <Checks
      session={session}
      read={data}
      pr={data.pr}
      busy={busy}
      onRefresh={() => void refresh()}
      onOpenFile={(path, line) => files?.open(session, { path, line })}
    />
  );
}
