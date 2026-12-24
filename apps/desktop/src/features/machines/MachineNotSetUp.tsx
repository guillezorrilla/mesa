import type { Config } from '@mesa/core';
import { useEffect, useEffectEvent } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';

/** A machine shown before it has a vault: its own setup is where that is done, not the Mac's first run. */
export function MachineNotSetUp(props: {
  machine: string;
  config: Config | undefined;
  /** Its setup made the profile. */
  onReady: () => void;
}) {
  const { setup } = usePlace();
  const { machine } = props;
  const ready = !!props.config;
  const onReady = useEffectEvent(props.onReady);
  useEffect(() => {
    if (ready) onReady();
  }, [ready]);
  return (
    <CenteredState
      message={`${machine} is not set up yet. A few parts are left, and Mesa does most of them.`}
      action={
        <Button data-testid="machine-go-on" onClick={() => setup(machine)}>
          Set up {machine}
        </Button>
      }
    />
  );
}
