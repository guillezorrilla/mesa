import type { CompanyPart } from '@mesa/core';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Question } from '../Question';
import type { CompanyGuide } from '../useCompanyGuide';
import { EmailEndings } from './signin/EmailEndings';
import { ProviderFields } from './signin/ProviderFields';
import { type Provider, useSignInAnswers } from './signin/useSignInAnswers';

const PROVIDERS = [
  ['google', 'Google'],
  ['microsoft', 'Microsoft (nobody has tried it yet)'],
  ['oidc', 'Okta or another (nobody has tried it yet)'],
] as const;
const NAMES = { google: 'Google', microsoft: 'Microsoft', oidc: 'your own provider' };
const either = new Intl.ListFormat('en', { type: 'disjunction' });

/** Whether people sign in with their work account, tried once with the admin's own. */
export function SignInStep({ guide, part }: { guide: CompanyGuide; part: CompanyPart }) {
  const { wrong } = guide;
  const of = useSignInAnswers(part);
  /** What the provider said of the admin's account, in this visit. */
  const [reported, setReported] = useState<string>();
  const { provider } = of;
  if (part.picked && part.passed) {
    const kept = part.answers['signIn.companies'] as string[] | undefined;
    return (
      <Question
        guide={guide}
        title="Work sign-in works"
        why={`You signed in with ${NAMES[provider]}. Your people do the same once, when they first open Mesa.`}
        next="Continue"
        onNext={() => guide.next()}
        other={{ label: 'Turn it off', onClick: () => void guide.later('sign-in') }}
      >
        {provider === 'google' && kept && (
          <p className="text-sm">
            {reported && `Google says your account belongs to ${reported}. `}
            Accounts ending in {either.format(kept)} can sign in.
          </p>
        )}
      </Question>
    );
  }
  const attempt = async () => {
    if (!(await guide.set('sign-in', of.answered))) return;
    const tried = await guide.attempt('sign-in');
    if (tried) setReported(tried.company ?? undefined);
  };
  const missing = provider === 'google' ? wrong?.company : undefined;
  return (
    <Question
      guide={guide}
      title="Must people sign in with their work account?"
      why="Only needed if your company asks for it. Mesa then works for your people only."
      given={of.answered}
      fields={['signIn.companies', 'signIn.issuer', 'signIn.clientId', 'signIn.clientSecret']}
      next="Try it with my account"
      working="Waiting for your browser..."
      disabled={of.empty}
      onNext={() => void attempt()}
      other={{
        label: 'Not now',
        always: true,
        onClick: () => void guide.later('sign-in').then((next) => next && guide.next(next)),
      }}
    >
      <div className="grid gap-2">
        <Label htmlFor="company-provider">They sign in with</Label>
        <NativeSelect
          id="company-provider"
          value={provider}
          onChange={(event) => of.pick(event.target.value as Provider)}
        >
          {PROVIDERS.map(([id, label]) => (
            <NativeSelectOption key={id} value={id}>
              {label}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </div>
      {provider === 'google' && (
        <EmailEndings endings={of.companies} onChange={of.setCompanies} wrong={wrong} />
      )}
      {missing && (
        <div className="flex items-center justify-between gap-3 rounded-lg border px-4 py-3 text-sm">
          <p className="min-w-0 break-words">Google says your account belongs to {missing}.</p>
          <Button
            type="button"
            size="sm"
            variant="outline"
            data-testid="ending-reported"
            onClick={() =>
              of.setCompanies([...of.companies.filter((company) => company.trim()), missing])
            }
          >
            Add {missing}
          </Button>
        </div>
      )}
      <ProviderFields of={of} wrong={wrong} />
    </Question>
  );
}
