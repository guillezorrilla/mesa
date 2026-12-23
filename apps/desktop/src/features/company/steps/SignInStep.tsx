import type { CompanyPart } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/ChoiceCards';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { Caution } from '../Caution';
import { GuideField } from '../GuideField';
import { GuideStep } from '../GuideStep';
import type { CompanyGuide } from '../useCompanyGuide';

const PROVIDERS = [
  ['google', 'Google Workspace', 'Tried with real accounts.'],
  ['microsoft', 'Microsoft Entra ID (untested)', 'Nobody has tried it with a real account yet.'],
  ['oidc', 'Okta or another (untested)', 'Nobody has tried it with a real account yet.'],
] as const;
const APPS = [
  ['mesa', "Mesa's sign-in app", 'The easy way. There is nothing to make.'],
  ['own', 'Our own, the strictest', 'Google then lets nobody outside your company in.'],
] as const;

type Provider = (typeof PROVIDERS)[number][0];

/** Which accounts people sign in with, tried once with the admin's own. */
export function SignInStep({ guide, part }: { guide: CompanyGuide; part: CompanyPart }) {
  const { answers } = part;
  const text = (key: string) => (typeof answers[key] === 'string' ? answers[key] : '');
  const known = (answers['signIn.companies'] as string[] | undefined)?.join(', ') ?? '';
  const [provider, setProvider] = useState((text('signIn.provider') || 'google') as Provider);
  const [app, setApp] = useState<'mesa' | 'own'>(text('signIn.clientId') ? 'own' : 'mesa');
  const [companies, setCompanies] = useState(known);
  const [issuer, setIssuer] = useState(text('signIn.issuer'));
  const [client, setClient] = useState(text('signIn.clientId'));
  const [secret, setSecret] = useState('');
  const { wrong } = guide;
  const own = provider === 'google' && app === 'own';
  // A provider may compare the whole redirect address, so its port is a fixed one.
  const port = answers['signIn.port'] ?? 47_821;
  const answered = {
    'signIn.provider': provider,
    ...(provider === 'oidc'
      ? { 'signIn.issuer': issuer, 'signIn.port': port }
      : { 'signIn.companies': companies.split(',') }),
    ...((own || (provider !== 'google' && client.trim())) && { 'signIn.clientId': client }),
    ...(own && secret && { 'signIn.clientSecret': secret }),
  };
  const clientField = (label: string, hint?: string) => (
    <GuideField
      field="signIn.clientId"
      label={label}
      hint={hint}
      value={client}
      onValue={setClient}
      wrong={wrong}
    />
  );
  return (
    <GuideStep
      guide={guide}
      title="Which accounts do people have?"
      given={answered}
      fields={['signIn.companies', 'signIn.issuer', 'signIn.clientId', 'signIn.clientSecret']}
      trying="Sign in with your own account in the browser..."
      onSubmit={() => void guide.answer('sign-in', answered, {})}
    >
      <ChoiceCards
        label="Provider"
        value={provider}
        choices={PROVIDERS}
        onChange={(next) => {
          setProvider(next);
          setCompanies(next === text('signIn.provider') ? known : '');
          setClient(next === text('signIn.provider') ? text('signIn.clientId') : '');
        }}
      />
      {provider === 'google' && (
        <GuideField
          field="signIn.companies"
          label="Your domain"
          placeholder="larkfield.com"
          value={companies}
          onValue={setCompanies}
          wrong={wrong}
        />
      )}
      {provider === 'microsoft' && (
        <>
          <GuideField
            field="signIn.companies"
            label="Your tenant ID"
            hint="Entra shows it as Directory (tenant) ID."
            value={companies}
            onValue={setCompanies}
            wrong={wrong}
          />
          {clientField(
            'Client ID of your own app',
            'Single tenant, for mobile and desktop, with the redirect address http://localhost/callback.',
          )}
        </>
      )}
      {provider === 'oidc' && (
        <>
          <GuideField
            field="signIn.issuer"
            label="Your provider's address"
            placeholder="https://larkfield.okta.com"
            value={issuer}
            onValue={setIssuer}
            wrong={wrong}
          />
          {clientField(
            'Client ID of the app you made there',
            `A native app without a secret, with the redirect address http://127.0.0.1:${port}/callback.`,
          )}
        </>
      )}
      {provider === 'google' && (
        <div className="grid gap-2">
          <p className="font-medium text-sm">Which sign-in app do you want to use?</p>
          <ChoiceCards label="Sign-in app" value={app} choices={APPS} onChange={setApp} />
        </div>
      )}
      {own && (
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
            {clientField('Client ID')}
            <GuideField
              field="signIn.clientSecret"
              label="Client secret"
              type="password"
              placeholder={text('signIn.clientId') ? 'Kept in the Keychain' : undefined}
              value={secret}
              onValue={setSecret}
              wrong={wrong}
            />
          </div>
          <Caution>Everyone with this file can read the secret.</Caution>
        </>
      )}
      <Muted size="xs">
        Continue opens your browser, so you can try it with your own account. Mesa keeps nothing of
        it.
      </Muted>
    </GuideStep>
  );
}
