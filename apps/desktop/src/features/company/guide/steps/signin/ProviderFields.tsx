import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Caution } from '../../Caution';
import { GuideField } from '../../GuideField';
import type { Wrong } from '../../useCompanyGuide';
import type { SignInAnswers } from './useSignInAnswers';

const APPS = [
  ['mesa', "Mesa's sign-in app", 'The easy way. There is nothing to make.'],
  ['own', 'Our own, the strictest', 'Google then lets nobody outside your company in.'],
] as const;

type Props = { of: SignInAnswers; wrong: Wrong | undefined };

/** What each provider asks for besides who the company is. */
export function ProviderFields({ of, wrong }: Props) {
  const client = (label: string, hint?: string) => (
    <GuideField
      field="signIn.clientId"
      label={label}
      hint={hint}
      value={of.client}
      onValue={of.setClient}
      wrong={wrong}
    />
  );
  if (of.provider === 'microsoft')
    return (
      <>
        <GuideField
          field="signIn.companies"
          label="Your tenant ID"
          hint="Entra shows it as Directory (tenant) ID."
          value={of.companies[0] ?? ''}
          onValue={(id) => of.setCompanies([id])}
          wrong={wrong}
        />
        {client(
          'Client ID of your own app',
          'Single tenant, for mobile and desktop, with the redirect address http://localhost/callback.',
        )}
      </>
    );
  if (of.provider === 'oidc')
    return (
      <>
        <GuideField
          field="signIn.issuer"
          label="Your provider's address"
          placeholder="https://larkfield.okta.com"
          value={of.issuer}
          onValue={of.setIssuer}
          wrong={wrong}
        />
        {client(
          'Client ID of the app you made there',
          `A native app without a secret, with the redirect address http://127.0.0.1:${of.port}/callback.`,
        )}
      </>
    );
  return (
    <FoldGroup name="Which sign-in app do you want to use?" folded={of.app === 'mesa'}>
      <div className="grid gap-4">
        <ChoiceCards label="Sign-in app" value={of.app} choices={APPS} onChange={of.setApp} />
        {of.app === 'own' && (
          <>
            <Muted>
              In a{' '}
              <ExternalLink href="https://console.cloud.google.com/auth/clients">
                Google Cloud project
              </ExternalLink>{' '}
              of your company, set the audience to Internal, then make a client of the type Desktop
              app.
            </Muted>
            <div className="grid grid-cols-2 gap-4">
              {client('Client ID')}
              <GuideField
                field="signIn.clientSecret"
                label="Client secret"
                type="password"
                placeholder={of.hasSecret ? 'Kept in the Keychain' : undefined}
                value={of.secret}
                onValue={of.setSecret}
                wrong={wrong}
              />
            </div>
            <Caution>Everyone with this file can read the secret.</Caution>
          </>
        )}
      </div>
    </FoldGroup>
  );
}
