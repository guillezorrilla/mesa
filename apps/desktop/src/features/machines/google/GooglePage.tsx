import { useState } from 'react';
import type { PageProps } from '../dialog/MachineDialog';
import { BillingPage } from './BillingPage';
import { ChoosePage, type Chosen } from './ChoosePage';
import { CreatingPage } from './CreatingPage';
import { SignInPage } from './SignInPage';
import { useGoogle } from './useGoogle';

/** Creates a machine at Google in three steps, or goes on with the one called `name`. */
export function GooglePage({ name, onView }: PageProps & { name?: string | undefined }) {
  const google = useGoogle(name, {
    done: (made) => onView({ view: 'work', name: made }),
    stopped: () => onView({ view: 'start' }),
  });
  /** What was typed, which a look at Google in between does not lose, and as which account. */
  const [typed, setTyped] = useState<{ account: string | undefined; chosen: Chosen }>();
  const { stand, choices } = google;
  const back = () => onView({ view: 'start' });
  if (google.name) return <CreatingPage name={google.name} google={google} />;
  if (stand?.at === 'billing') return <BillingPage stand={stand} google={google} onBack={back} />;
  if (stand?.at === 'choose' && choices) {
    const { account, name: free = '' } = choices;
    const { name, place, ...theirs } = typed?.chosen ?? { name: free };
    return (
      <ChoosePage
        choices={choices}
        // Another account has other projects, and other ways to pay.
        chosen={{ name, place, ...(typed?.account === account && theirs) }}
        google={google}
        onBack={back}
        onChange={(chosen) => setTyped({ account, chosen })}
      />
    );
  }
  return <SignInPage google={google} onBack={back} />;
}
