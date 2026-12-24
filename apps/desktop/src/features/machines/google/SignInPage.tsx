import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../dialog/MachinePage';
import { OutLink } from '../OutLink';
import type { Google } from './GooglePage';

/** Step 1: a sign-in of Mesa's own, in the browser. */
export function SignInPage({ google, onBack }: { google: Google; onBack: () => void }) {
  const { stand, busy, error, look } = google;
  const [signing, setSigning] = useState(false);
  const absent = stand?.why === 'no-gcloud';
  // Signed in already, and Google did not answer what comes after.
  const signedIn = stand !== undefined && stand.at !== 'sign-in';
  const go = (signIn: boolean) => {
    setSigning(signIn);
    look({ signIn });
  };
  return (
    <MachinePage
      title="Create a machine at Google"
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
              {busy && signing ? 'Finish in your browser' : 'Sign in to Google'}
            </Button>
          )}
        </div>
      }
    >
      {!stand && !error && <Working>Looking for a sign-in to Google.</Working>}
      {stand && (!stand.why || absent) && <p className="text-sm">{stand.message}</p>}
      <ErrorLine className="wrap-anywhere">
        {error?.message ?? (stand?.why && !absent ? stand.message : undefined)}
      </ErrorLine>
    </MachinePage>
  );
}
