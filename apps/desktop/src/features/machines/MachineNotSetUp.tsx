import type { Config } from '@mesa/core';
import { useEffect, useEffectEvent } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';

/** A machine shown before it has a vault: its own page is where it gets one, not the Mac's first run. */
export function MachineNotSetUp(props: {
  machine: string;
  config: Config | undefined;
  /** It has a profile now. */
  onReady: () => void;
}) {
  const { work } = usePlace();
  const { machine } = props;
  const ready = !!props.config;
  const onReady = useEffectEvent(props.onReady);
  useEffect(() => {
    if (ready) onReady();
  }, [ready]);
  return (
    <CenteredState
      message={`${machine} is empty. Bring your work to it, or start with nothing.`}
      action={
        <Button data-testid="machine-go-on" onClick={() => work(machine)}>
          Go on with {machine}
        </Button>
      }
    />
  );
}
