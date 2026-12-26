import type { CompanyPart } from '@mesa/core';
import { useState } from 'react';

export type Provider = 'google' | 'microsoft' | 'oidc';

/** What is filled in of the sign-in, and the answers it makes for the provider picked. */
export function useSignInAnswers({ answers }: CompanyPart) {
  const text = (key: string) => (typeof answers[key] === 'string' ? answers[key] : '');
  const before = (text('signIn.provider') || 'google') as Provider;
  const known = (answers['signIn.companies'] as string[] | undefined) ?? [''];
  const [provider, setProvider] = useState(before);
  const [companies, setCompanies] = useState(known);
  const [app, setApp] = useState<'mesa' | 'own'>(
    before === 'google' && text('signIn.clientId') ? 'own' : 'mesa',
  );
  const [issuer, setIssuer] = useState(text('signIn.issuer'));
  const [client, setClient] = useState(text('signIn.clientId'));
  const [secret, setSecret] = useState('');
  // A provider may compare the whole redirect address, so its port is a fixed one.
  const port = answers['signIn.port'] ?? 47_821;
  const own = provider === 'google' && app === 'own';
  const answered = {
    'signIn.provider': provider,
    ...(provider === 'oidc'
      ? { 'signIn.issuer': issuer, 'signIn.port': port }
      : { 'signIn.companies': companies }),
    ...((own || (provider !== 'google' && client.trim())) && { 'signIn.clientId': client }),
    ...(own && secret && { 'signIn.clientSecret': secret }),
  };
  return {
    answered,
    provider,
    /** Another provider knows the company by another word. */
    pick: (next: Provider) => {
      setProvider(next);
      setCompanies(next === before ? known : ['']);
      setClient(next === before ? text('signIn.clientId') : '');
    },
    companies,
    setCompanies,
    app,
    setApp,
    issuer,
    setIssuer,
    client,
    setClient,
    secret,
    setSecret,
    hasSecret: text('signIn.clientId') !== '',
    port,
    empty: provider !== 'oidc' && companies.every((company) => !company.trim()),
  };
}

export type SignInAnswers = ReturnType<typeof useSignInAnswers>;
