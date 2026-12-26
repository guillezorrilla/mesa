import type { SourceRow } from '@mesa/core';
import type { ComponentProps } from 'react';
import { warningOf } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useConnect } from '@/lib/calls/useConnect';

/**
 * Signs in to a Source in the browser: Connect, or Reconnect for one whose sign-in stopped working.
 * `onDone` reads again what shows its state, after a sign-in that failed too.
 */
export function ConnectButton({
  source,
  onDone,
  disabled,
  ...props
}: {
  source: Pick<SourceRow, 'id' | 'connected'>;
  onDone: () => unknown;
} & Omit<ComponentProps<typeof Button>, 'children' | 'onClick' | 'type'>) {
  const { acting, act } = useAct();
  const { signingIn, connect } = useConnect();
  return (
    <Button
      type="button"
      size="sm"
      disabled={disabled || acting}
      onClick={() =>
        void act(async () => {
          const result = await connect(source.id);
          await onDone();
          return result && warningOf(result);
        })
      }
      {...props}
    >
      {signingIn ? 'Waiting for sign-in...' : source.connected ? 'Reconnect' : 'Connect'}
    </Button>
  );
}
