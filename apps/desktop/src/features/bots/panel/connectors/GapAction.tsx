import type { BotPlaceGap } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { PutOnGitHub } from '@/features/prs/setup/PutOnGitHub';
import { ConnectButton } from '@/features/sources/ConnectButton';
import { useNavigate } from '@/lib/window/useNavigate';

/**
 * The step that closes `gap`, in the flow that has it already: signing in to the Source, the
 * project's pull request setup, or its Tickets tab. On GitHub or Bitbucket, a project with no
 * origin is offered to be put there too. None when there is nothing to do here.
 */
export function GapAction(props: {
  gap: BotPlaceGap;
  place: string;
  project: string;
  onDone: () => unknown;
}) {
  const { gap, project } = props;
  const navigate = useNavigate();
  const forge = props.place === 'github' || props.place === 'bitbucket';
  const step = gap.connect ? (
    <ConnectButton
      source={{ id: gap.connect, connected: gap.state === 'needs-reconnect' }}
      variant="outline"
      onDone={props.onDone}
    />
  ) : (
    navigate &&
    (gap.next || gap.state === 'not-followed') && (
      <Button
        size="sm"
        variant="outline"
        onClick={() =>
          navigate(
            gap.next
              ? { kind: 'prs-setup', project }
              : { kind: 'project', name: project, tab: 'tickets' },
          )
        }
      >
        {gap.state === 'not-followed'
          ? 'Follow a view'
          : gap.state === 'not-connected'
            ? 'Connect'
            : 'How to'}
      </Button>
    )
  );
  return (
    <span className="flex gap-2">
      {forge && <PutOnGitHub project={project} shape="button" />}
      {step}
    </span>
  );
}
