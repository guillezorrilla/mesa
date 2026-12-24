import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../dialog/MachinePage';
import { OutLink } from '../OutLink';
import type { Making } from './useCloud';

/** Step 1: a sign-in of Mesa's own, in the browser. */
export function SignInPage({ making, onBack }: { making: Making; onBack: () => void }) {
  const { stand, busy, error, look } = making;
  const { short } = making.cloud;
  const [signing, setSigning] = useState(false);
  const absent = stand?.why === 'no-tool';
  // Signed in already, and the cloud did not answer what comes after.
  const signedIn = stand !== undefined && stand.at !== 'sign-in';
  const go = (signIn: boolean) => {
    setSigning(signIn);
    look({ signIn });
  };
  return (
    <MachinePage
      title={`Create a machine at ${short}`}
      line="Step 1 of 3"
      onBack={onBack}
      foot={
        <div className="flex justify-end gap-2">
          {stand?.link && <OutLink size="default" link={stand.link} />}
          {absent || signedIn || !stand ? (
            <Button disabled={busy} onClick={() => go(false)}>
              {absent ? 'I installed it' : 'Try again'}
            </Button>
          ) : (
            <Button disabled={busy} onClick={() => go(true)}>
              {busy && signing ? 'Finish in your browser' : `Sign in to ${short}`}
            </Button>
          )}
        </div>
      }
    >
      {!stand && !error && <Working>Looking for a sign-in to {short}.</Working>}
      {stand && (!stand.why || absent) && <p className="text-sm">{stand.message}</p>}
      <ErrorLine className="wrap-anywhere">
        {error?.message ?? (stand?.why && !absent ? stand.message : undefined)}
      </ErrorLine>
    </MachinePage>
  );
}
