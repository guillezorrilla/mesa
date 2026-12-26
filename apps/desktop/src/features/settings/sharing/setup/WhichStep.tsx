import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { StepFoot } from './StepFoot';
import type { BucketSetupState } from './useBucketSetup';

const WHICH = [
  ['new', 'Make a new one', 'Mesa fills in everything. You can change it.'],
  [
    'have',
    'Use one I have',
    'Mesa makes a key for it. Your files and the rules it has stay as they are.',
  ],
] as const;

export function WhichStep({ setup }: { setup: BucketSetupState }) {
  return (
    <>
      <ChoiceCards
        label="Bucket"
        value={setup.make === 'have' ? 'have' : 'new'}
        choices={WHICH}
        onChange={setup.setMake}
      />
      <Muted size="xs">A bucket is a place for files at the provider that belongs to you.</Muted>
      <ErrorLine className="text-xs">{setup.refusal?.message}</ErrorLine>
      <StepFoot
        onBack={() => setup.go('provider')}
        next="Continue"
        busy={setup.busy}
        // Filled in once: what was typed since stays.
        onNext={() => (setup.been('name') ? setup.go('name') : void setup.fill())}
      />
    </>
  );
}
