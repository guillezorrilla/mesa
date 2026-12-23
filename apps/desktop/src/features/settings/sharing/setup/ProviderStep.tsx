import { ChoiceCards } from '@/components/ChoiceCards';
import { Muted } from '@/components/Muted';
import { StepFoot } from '@/components/StepFoot';
import type { BucketSetupState } from './useBucketSetup';

const PROVIDERS = [
  ['aws', 'AWS', 'You paste one command.'],
  ['gcs', 'Google Cloud', 'You paste one command.'],
  ['r2', 'Cloudflare R2', 'Four short steps on their pages.'],
  ['b2', 'Backblaze B2', 'Four short steps on their pages.'],
  ['other', 'Another store', 'For people who already have all the values.'],
] as const;

export function ProviderStep({ setup }: { setup: BucketSetupState }) {
  return (
    <>
      <ChoiceCards
        label="Provider"
        value={setup.provider}
        choices={PROVIDERS}
        onChange={setup.setProvider}
      />
      <Muted size="xs">
        The provider bills you, not Mesa, and may ask for a card. A small team usually pays less
        than a dollar a month.
      </Muted>
      <StepFoot next="Continue" onNext={() => setup.go('which')} />
    </>
  );
}
