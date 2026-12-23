import { useEffect, useRef } from 'react';
import { NamedSteps } from '@/components/NamedSteps';
import { CommandStep } from './CommandStep';
import { DoneStep } from './DoneStep';
import { NameStep } from './NameStep';
import { PageStep } from './PageStep';
import { PasteStep } from './PasteStep';
import { ProviderStep } from './ProviderStep';
import type { BucketSetupState, Step } from './useBucketSetup';
import { WhichStep } from './WhichStep';

const BAR: readonly (readonly [Step, string])[] = [
  ['provider', 'Provider'],
  ['which', 'Bucket'],
  ['name', 'Name'],
  ['make', 'Make it'],
  ['paste', 'Paste'],
];

/** How far along the five steps are. */
export function BucketBar({ step }: { step: Step }) {
  const found = BAR.findIndex(([id]) => id === step);
  const at = found < 0 ? BAR.length - 1 : found;
  return <NamedSteps steps={BAR.map(([, label]) => label)} current={at} />;
}

function title({ step, make, guide, page }: BucketSetupState) {
  switch (step) {
    case 'provider':
      return 'Where do you want to keep your shares?';
    case 'which':
      return 'Do you have a bucket for this?';
    case 'name':
      return {
        new: 'Name your bucket',
        have: 'Which bucket?',
        rule: 'When are old files deleted?',
        key: 'A new key',
      }[make];
    case 'make': {
      if (guide?.command)
        return make === 'new' || make === 'have'
          ? 'One command makes all of this'
          : 'One command makes this';
      const count = guide?.steps.length ?? 0;
      const name = guide?.steps[page]?.title;
      return count > 1 ? `${name} (${page + 1} of ${count})` : name;
    }
    case 'paste':
      return guide?.terminal ? 'Paste the line' : `Paste what ${guide?.label} shows`;
    case 'done':
      return 'Your bucket works';
  }
}

/** The step on screen, one at a time; its title has the focus as it opens. */
export function BucketSteps(props: { setup: BucketSetupState; onDone: () => void }) {
  const { setup } = props;
  const { step, page, guide, connected } = setup;
  const heading = useRef<HTMLHeadingElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the title is read out as each step opens.
  useEffect(() => heading.current?.focus(), [step, page]);
  return (
    <section data-testid="bucket-steps" data-step={step} className="space-y-4">
      <h3 ref={heading} tabIndex={-1} className="text-base font-medium outline-none">
        {title(setup)}
      </h3>
      {step === 'provider' && <ProviderStep setup={setup} />}
      {step === 'which' && <WhichStep setup={setup} />}
      {step === 'name' && <NameStep setup={setup} />}
      {step === 'make' &&
        guide &&
        (guide.command ? (
          <CommandStep setup={setup} guide={guide} />
        ) : (
          <PageStep setup={setup} guide={guide} />
        ))}
      {step === 'paste' && guide && <PasteStep setup={setup} guide={guide} />}
      {step === 'done' && guide && connected && (
        <DoneStep
          connected={connected}
          guide={guide}
          company={setup.company}
          onDone={props.onDone}
        />
      )}
    </section>
  );
}
