import { clock } from '@mesa/core/browser';
import { ArrowLeftRight, Unplug } from 'lucide-react';
import { said } from '@/components/status/Toast';
import { WorkspaceBar } from '@/components/status/WorkspaceBar';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';

/** Over the workspace while the shown machine is away, or has another Mesa than this Mac. */
export function MachineBar() {
  const { machine, status, live, readAt, known, connect } = usePlace();
  const run = useRun();
  const { acting, act } = useAct();
  if (!machine || !status) return null;
  if (!live) {
    const trying = status.state !== 'away';
    return (
      <WorkspaceBar
        label="Machine"
        testId="machine-bar"
        icon={Unplug}
        title={`Not connected to ${machine}. Trying again.`}
        text={`${readAt ? `What you see was read at ${clock(readAt)}. ` : ''}Actions are off until it is back.`}
      >
        <Button size="sm" disabled={trying} onClick={connect}>
          {trying ? 'Connecting' : 'Connect'}
        </Button>
      </WorkspaceBar>
    );
  }
  if (!known || !status.version || status.version === known.version) return null;
  const update = async () => {
    const done = await run('update.install');
    if (!done) return undefined;
    return said(
      done.outcome === 'installed'
        ? `${machine} has Mesa ${done.latest} now`
        : `${machine} has the newest Mesa already. This app is the older one.`,
    );
  };
  return (
    <WorkspaceBar
      label="Machine"
      testId="machine-bar"
      icon={ArrowLeftRight}
      title="Versions differ."
      text={`Your Mac has Mesa ${known.version}. ${machine} has ${status.version}.`}
    >
      <Button size="sm" disabled={acting} onClick={() => void act(update)}>
        {acting ? 'Updating' : `Update ${machine}`}
      </Button>
    </WorkspaceBar>
  );
}
