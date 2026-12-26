import type { CloudStand } from '@mesa/core';
import { useState } from 'react';
import { Notice } from '@/components/status/Notice';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { MachinePage } from '../dialog/MachinePage';
import { OutLink } from '../OutLink';
import type { Making } from './useCloud';

/** Signed in, with no way to pay: what to do at the cloud, and a look again. Mesa never asks for a card. */
export function BillingPage(props: { stand: CloudStand; making: Making; onBack: () => void }) {
  const { stand, making } = props;
  const { short, payNote } = making.cloud;
  const [looked, setLooked] = useState(false);
  const none = stand.why === 'no-billing' || stand.why === 'billing-closed';
  return (
    <MachinePage
      title={none ? `${short} needs a way to pay` : `Create a machine at ${short}`}
      line="Step 1 of 3"
      onBack={props.onBack}
      out="Cancel"
      foot={
        <Button
          disabled={making.busy}
          onClick={() => {
            setLooked(true);
            making.look();
          }}
        >
          {making.busy ? 'Looking...' : none ? 'I added it, look again' : 'Look again'}
        </Button>
      }
    >
      <div className="space-y-2">
        <p className="wrap-anywhere text-sm">{stand.message}</p>
        <Button
          size="sm"
          variant="outline"
          disabled={making.busy}
          onClick={() => {
            setLooked(false);
            making.look({ signIn: true });
          }}
        >
          Use another account
        </Button>
      </div>
      {none && stand.link && (
        <>
          <ol className="space-y-4">
            <NumberedStep
              n={1}
              title={`Add it at ${short}`}
              line={`You do this on ${short}'s own page. Mesa never sees your card.`}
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
          {payNote && <Muted size="xs">{payNote}</Muted>}
        </>
      )}
      {making.error ? (
        <Notice title={`${short} could not be asked`}>{making.error.message}</Notice>
      ) : (
        looked &&
        none &&
        !making.busy && (
          <Notice tone="warning" title={`${short} does not show an active one yet`}>
            It can take a minute, so look again.
          </Notice>
        )
      )}
    </MachinePage>
  );
}
