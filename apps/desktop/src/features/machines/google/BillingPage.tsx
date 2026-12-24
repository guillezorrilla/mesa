import type { GoogleStand } from '@mesa/core';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../dialog/MachinePage';
import { OutLink } from '../OutLink';
import type { Google } from './GooglePage';

/** Signed in, with no way to pay: what to do at Google, and a look again. Mesa never asks for a card. */
export function BillingPage(props: { stand: GoogleStand; google: Google; onBack: () => void }) {
  const { stand, google } = props;
  const [looked, setLooked] = useState(false);
  const none = stand.why === 'no-billing' || stand.why === 'billing-closed';
  return (
    <MachinePage
      title={none ? 'Google needs a way to pay' : 'Create a machine at Google'}
      line="Step 1 of 3"
      onBack={props.onBack}
      foot={
        <div className="flex justify-end gap-2">
          <Button
            variant="outline"
            disabled={google.busy}
            onClick={() => {
              setLooked(false);
              google.look({ signIn: true });
            }}
          >
            Use another account
          </Button>
          <Button
            disabled={google.busy}
            onClick={() => {
              setLooked(true);
              google.look();
            }}
          >
            {google.busy ? 'Looking' : none ? 'I added it, look again' : 'Look again'}
          </Button>
        </div>
      }
    >
      <p className="wrap-anywhere text-sm">{stand.message}</p>
      {none && stand.link && (
        <>
          <ol className="space-y-4">
            <NumberedStep
              n={1}
              title="Add it at Google"
              line="You do this on Google's own page. Mesa never sees your card."
            >
              <div>
                <OutLink link={stand.link} />
              </div>
            </NumberedStep>
            <NumberedStep
              n={2}
              title="Come back here"
              line="Mesa looks again and goes on. Nothing has been made yet."
            />
          </ol>
          <Muted size="xs">
            Closed one before? You can usually open it again there, or add a new one. Not one of a
            free trial that ended, nor one whose payments profile was closed.
          </Muted>
        </>
      )}
      <ErrorLine>
        {google.error?.message ??
          (looked && none && !google.busy
            ? 'Google does not show an active one yet. It can take a minute, so look again.'
            : undefined)}
      </ErrorLine>
    </MachinePage>
  );
}
