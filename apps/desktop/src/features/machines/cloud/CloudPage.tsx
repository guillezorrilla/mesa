import type { CloudId } from '@mesa/core';
import { useState } from 'react';
import type { PageProps } from '../dialog/MachineDialog';
import { BillingPage } from './BillingPage';
import { ChoosePage, type Chosen } from './ChoosePage';
import { CreatingPage } from './CreatingPage';
import { CLOUDS } from './clouds';
import { SignInPage } from './SignInPage';
import { useCloud } from './useCloud';

/** Creates a machine at a cloud in three steps, or goes on with the one called `name`. */
export function CloudPage(props: PageProps & { cloud: CloudId; name?: string | undefined }) {
  const { onView } = props;
  const making = useCloud(CLOUDS[props.cloud], props.name, {
    done: (made) => onView({ view: 'work', name: made }),
    stopped: () => onView({ view: 'start' }),
  });
  /** What was typed, which a look at the cloud in between does not lose, and as which account. */
  const [typed, setTyped] = useState<{ account: string | undefined; chosen: Chosen }>();
  const { stand, choices } = making;
  const back = () => onView({ view: 'start' });
  if (making.name) return <CreatingPage name={making.name} making={making} />;
  if (stand?.at === 'billing') return <BillingPage stand={stand} making={making} onBack={back} />;
  if (stand?.at === 'choose' && choices) {
    const { account, name: free = '' } = choices;
    const { name, place, ...theirs } = typed?.chosen ?? { name: free };
    return (
      <ChoosePage
        choices={choices}
        // Another account has other projects, and other ways to pay.
        chosen={{ name, place, ...(typed?.account === account && theirs) }}
        making={making}
        onBack={back}
        onChange={(chosen) => setTyped({ account, chosen })}
      />
    );
  }
  return <SignInPage making={making} onBack={back} />;
}
