import { ChoiceCards } from '@/components/ChoiceCards';
import { Muted } from '@/components/Muted';
import { StepFoot } from '@/components/StepFoot';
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
      {setup.refusal && (
        <p role="alert" className="text-xs text-destructive">
          {setup.refusal.message}
        </p>
      )}
      <StepFoot
        onBack={() => setup.go('provider')}
        next="Continue"
        busy={setup.busy}
        onNext={() => void setup.fill()}
      />
    </>
  );
}
