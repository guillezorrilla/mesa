import type { CompanyWelcome } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { providerName, useSignInContext } from '@/features/organization/useSignIn';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { GuideField } from '../guide/GuideField';
import { CompanyWords } from './CompanyWords';

type Told = Extract<CompanyWelcome, { managed: true }>;

/**
 * What a person's company set on this Mac, what it can see and what it cannot. Until they read it
 * Continue says so to Mesa, which then does what the page named, and signs them in where that is asked.
 */
export function WelcomeDialog(props: { told: Told; onRead: () => void; onClose: () => void }) {
  const { told } = props;
  const call = useCall();
  const { acting, act } = useAct();
  const signIn = useSignInContext();
  const openSettings = useOpenSettings();
  const [key, setKey] = useState('');
  const [secret, setSecret] = useState('');
  const pair = told.needs.recordKey === 'pair';
  const [error, setError] = useState<{ message: string; field: 'record-key' | 'continue' }>();
  const provider = signIn?.status?.provider;
  const signsIn = told.signIn && !!provider && !signIn?.status?.person;
  // Read before, and nothing is left to do.
  const reads = told.seen && told.will.length === 0 && !told.needs.recordKey;
  const label = reads ? 'Close' : signsIn ? `Sign in with ${providerName(provider)}` : 'Continue';
  const goOn = () =>
    act(async () => {
      setError(undefined);
      if (key.trim() || secret.trim()) {
        const given = pair ? `${key.trim()}\n${secret.trim()}` : key.trim();
        const kept = await call('audit.key', { key: given });
        if (!kept.ok) {
          setError({ message: kept.error.message, field: 'record-key' });
          return undefined;
        }
      }
      const read = await call('company.continue');
      if (!read.ok) {
        setError({ message: read.error.message, field: 'continue' });
        return undefined;
      }
      if (signsIn) void signIn?.start();
      props.onRead();
      return undefined;
    });
  return (
    <ActionDialog
      testId="company-welcome"
      title={`${told.company} manages Mesa on this Mac`}
      description={
        told.seen
          ? 'What that means for you.'
          : `${signsIn ? 'Sign in with your work account to start.' : 'Shown once.'} It stays in Settings > Organization.`
      }
      size="medium"
      finished
      submit={{
        label,
        testId: 'company-welcome-yes',
        disabled: acting,
      }}
      onSubmit={() => (reads ? props.onClose() : void goOn())}
      onCancel={props.onClose}
    >
      <CompanyWords screen={told} />
      {told.needs.recordKey && (
        <GuideField
          field="record-key"
          label={`The ${pair ? 'access key' : 'key'} ${told.company} gave you`}
          hint="For its activity record. It stays in this Mac's Keychain. You can add it later in Settings, Organization."
          type="password"
          value={key}
          onValue={setKey}
          wrong={error}
        />
      )}
      {pair && (
        <GuideField
          field="record-secret"
          label="Its secret key"
          type="password"
          value={secret}
          onValue={setSecret}
          wrong={undefined}
        />
      )}
      {told.needs.shareKey && (
        <div className="flex items-center justify-between gap-3 text-sm">
          <Muted>To share a session you need a key for {told.company}'s storage.</Muted>
          {openSettings && (
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => openSettings('sharing')}
            >
              Add it
            </Button>
          )}
        </div>
      )}
      {error?.field === 'continue' && <ErrorLine>{error.message}</ErrorLine>}
    </ActionDialog>
  );
}
