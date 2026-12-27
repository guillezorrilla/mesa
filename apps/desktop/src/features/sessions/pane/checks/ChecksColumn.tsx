import { use, useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Button } from '@/components/ui/button';
import { Checks } from '@/features/prs/checks/Checks';
import { useChecks } from '@/features/prs/checks/useChecks';
import { PrForm } from '@/features/prs/create/PrForm';
import { PutOnGitHub } from '@/features/prs/setup/PutOnGitHub';
import { useNoOrigin } from '@/features/prs/setup/useNoOrigin';
import { useNavigate } from '@/lib/window/useNavigate';
import { SessionFilesContext } from '../files/sessionFiles';
import { PanelBody } from '../PanelBody';

type Of = { session: string; project: string; checkout?: string };

/** The pull request of the session's branch: its checks and comments, or the way to have one. */
export function ChecksColumn(props: Of & { branch?: string }) {
  const noOrigin = useNoOrigin(props.project);
  return (
    <PanelBody label="Pull request checks">
      {!props.branch ? (
        <CenteredState message="Switch to a branch in Git to see its pull request checks." />
      ) : noOrigin ? (
        <CenteredState
          message={`${props.project} is only on this Mac, so it has no pull requests.`}
          action={<PutOnGitHub project={props.project} shape="button" />}
        />
      ) : (
        <BranchChecks key={`${props.project} ${props.branch}`} {...props} branch={props.branch} />
      )}
    </PanelBody>
  );
}

function BranchChecks({ session, project, checkout, branch }: Of & { branch: string }) {
  const [form, setForm] = useState(false);
  const { data, error, busy, refresh } = useChecks(project, { branch });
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
  if (!data.pr && form)
    return (
      <div className="min-h-0 flex-1 overflow-y-auto pt-3">
        <PrForm
          project={project}
          checkout={checkout}
          branch={branch}
          onClose={() => setForm(false)}
          onMade={() => {
            setForm(false);
            void refresh();
          }}
        />
      </div>
    );
  if (!data.pr)
    return (
      <CenteredState
        message="No pull request yet. Its checks and comments show here."
        action={
          <Button size="sm" onClick={() => setForm(true)}>
            Create PR
          </Button>
        }
      />
    );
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
