import type { BotPlaceGap } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { ConnectButton } from '@/features/sources/ConnectButton';
import { useNavigate } from '@/lib/useNavigate';

/**
 * The step that closes `gap`, in the flow that has it already: signing in to the Source, the
 * project's pull request setup, or its Tickets tab. None when there is nothing to do here.
 */
export function GapAction(props: { gap: BotPlaceGap; project: string; onDone: () => unknown }) {
  const { gap, project } = props;
  const navigate = useNavigate();
  if (gap.connect)
    return (
      <ConnectButton
        source={{ id: gap.connect, connected: gap.state === 'needs-reconnect' }}
        variant="outline"
        onDone={props.onDone}
      />
    );
  if (!navigate || !(gap.next || gap.state === 'not-followed')) return null;
  return (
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
  );
}
