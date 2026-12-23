import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { StepProps } from './StepActions';
import { useStep } from './useStep';

/** The machine's vault: a new one, or this Mac's notes copied there once the person agreed. */
export function VaultStep({ machine, onDone }: StepProps) {
  const { acting, error, run } = useStep(onDone);
  const [asking, setAsking] = useState(false);
  return (
    <>
      {asking ? (
        <div className="space-y-2">
          <Muted>
            Every note of your vault is copied to {machine}. Whoever can read the machine's disk can
            read them. Your own vault is not changed, and stays where it is.
          </Muted>
          <div className="flex gap-2">
            <Button
              size="sm"
              disabled={acting}
              onClick={() => run((mac) => mac.call('machines.vault.send', { name: machine }))}
            >
              {acting ? 'Copying' : 'Copy my vault'}
            </Button>
            <Button size="sm" variant="ghost" disabled={acting} onClick={() => setAsking(false)}>
              Cancel
            </Button>
          </div>
        </div>
      ) : (
        <div className="flex flex-wrap gap-2">
          <Button
            size="sm"
            variant="outline"
            disabled={acting}
            onClick={() => run((mac) => mac.call('machines.vault.new', { name: machine }))}
          >
            {acting ? 'Making it' : 'Start a new one'}
          </Button>
          <Button size="sm" variant="outline" disabled={acting} onClick={() => setAsking(true)}>
            Copy this Mac's
          </Button>
        </div>
      )}
      <ErrorLine>{error}</ErrorLine>
    </>
  );
}
