import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import type { Company } from './company';
import { PersonRow } from './PersonRow';
import { providerName, type SignIn } from './useSignIn';

/** The first row of Settings > Organization while the company names a provider: who is signed in, or the way to. */
export function SignInRow({ company, signIn }: { company: Company; signIn: SignIn }) {
  const { running } = signIn;
  const [asking, setAsking] = useState(false);
  const { provider, person, required, problem } = signIn.status ?? {};
  if (!provider) return null;
  const what =
    running === 1 ? 'Your running session keeps' : `Your ${running} running sessions keep`;
  if (!person)
    return (
      <PersonRow
        title="You are not signed in"
        text={problem ?? `${company.title} ${required ? 'asks you' : 'lets you choose'} to sign in`}
      >
        <Button
          size="sm"
          variant="outline"
          disabled={signIn.waiting || !!problem}
          onClick={() => void signIn.start()}
        >
          {signIn.waiting ? 'Go to your browser' : `Sign in with ${providerName(provider)}`}
        </Button>
      </PersonRow>
    );
  const name = person.name ?? person.email ?? person.id;
  const address = person.name && person.email ? `${person.email}, signed` : 'Signed';
  return (
    <>
      <PersonRow
        avatar={name.split('@')[0]}
        title={name}
        text={`${address} in with ${providerName(provider)}`}
      >
        <Button size="sm" variant="outline" onClick={() => setAsking(true)}>
          Sign out
        </Button>
      </PersonRow>
      {asking && (
        <ActionDialog
          testId="sign-out-dialog"
          title={`Sign out of ${company.name}?`}
          description={[
            required && 'You cannot start a session until you sign in again.',
            running > 0 && `${what} running.`,
          ]
            .filter(Boolean)
            .join(' ')}
          submit={{ label: 'Sign out', testId: 'sign-out-confirm', disabled: signIn.busy }}
          onSubmit={() => void signIn.signOut().then(() => setAsking(false))}
          onCancel={() => setAsking(false)}
        />
      )}
    </>
  );
}
