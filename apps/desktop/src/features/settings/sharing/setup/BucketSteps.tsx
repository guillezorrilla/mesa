import { type ReactNode, useEffect, useRef } from 'react';
import { StepStack } from '@/components/steps/StepStack';
import { CommandStep } from './CommandStep';
import { DoneStep } from './DoneStep';
import { NameStep } from './NameStep';
import { PageStep } from './PageStep';
import { PasteStep } from './PasteStep';
import { ProviderStep } from './ProviderStep';
import type { BucketSetupState, Step } from './useBucketSetup';
import { WhichStep } from './WhichStep';

type Part = Exclude<Step, 'done'>;

const PARTS: readonly (readonly [Part, string])[] = [
  ['provider', 'Provider'],
  ['which', 'Bucket'],
  ['name', 'Name'],
  ['make', 'Make it'],
  ['paste', 'Paste'],
];
/** A new rule or key is for a bucket that is there: only its last parts are to do, and a rule has no key to paste. */
const NAMES = { rule: 'Old files', key: 'Key' } as const;
function partsOf({ make }: BucketSetupState) {
  if (make !== 'rule' && make !== 'key') return PARTS;
  return PARTS.filter(
    ([id]) => id === 'name' || id === 'make' || (id === 'paste' && make === 'key'),
  ).map(([id, title]) => [id, id === 'name' ? NAMES[make] : title] as const);
}

/** What the part asks, or what is done in it. */
function lineOf(part: Part, { make, guide, page }: BucketSetupState) {
  switch (part) {
    case 'provider':
      return 'Where do you want to keep your shares?';
    case 'which':
      return 'Do you have a bucket for this?';
    case 'name':
      return {
        new: 'Name your bucket.',
        have: 'Which bucket?',
        rule: 'When are old files deleted?',
        key: 'A new key.',
      }[make];
    case 'make': {
      if (guide?.command)
        return make === 'new' || make === 'have'
          ? 'One command makes all of this.'
          : 'One command makes this.';
      const count = guide?.steps.length ?? 0;
      const name = guide?.steps[page]?.title;
      return count > 1 ? `${name} (${page + 1} of ${count})` : name;
    }
    case 'paste':
      return guide?.terminal ? 'Paste the line.' : `Paste what ${guide?.label} shows.`;
  }
}

/** The parts under each other with one open, then what the try of the bucket found. */
export function BucketSteps(props: {
  setup: BucketSetupState;
  /** The form for a store Mesa has no guide for, in the place of the parts after the first. */
  other: ReactNode;
  onDone: () => void;
}) {
  const { setup } = props;
  const { step, page, guide, connected, busy } = setup;
  if (step === 'done')
    return guide && connected ? (
      <Works>
        <DoneStep connected={connected} guide={guide} onDone={props.onDone} />
      </Works>
    ) : null;
  if (setup.provider === 'other')
    return (
      <StepStack
        at={step === 'provider' ? 0 : 1}
        onOpen={(index) => setup.go(index === 0 ? 'provider' : 'which')}
        parts={[
          {
            id: 'provider',
            title: 'Provider',
            line: lineOf('provider', setup),
            done: setup.been('which'),
            opens: true,
            body: <ProviderStep setup={setup} />,
          },
          {
            id: 'values',
            title: 'The values of your store',
            done: false,
            opens: setup.been('which'),
            body: props.other,
          },
        ]}
      />
    );
  const bodies: Record<Part, ReactNode> = {
    provider: <ProviderStep setup={setup} />,
    which: <WhichStep setup={setup} />,
    name: <NameStep setup={setup} />,
    make:
      guide &&
      (guide.command ? (
        <CommandStep key={guide.command} setup={setup} guide={guide} />
      ) : (
        <PageStep setup={setup} guide={guide} />
      )),
    paste: guide && <PasteStep setup={setup} guide={guide} />,
  };
  const parts = partsOf(setup);
  return (
    <StepStack
      at={parts.findIndex(([id]) => id === step)}
      view={page}
      onOpen={(index) => {
        const to = parts[index]?.[0];
        if (to) setup.go(to);
      }}
      parts={parts.map(([id, title], index) => ({
        id,
        title,
        line: lineOf(id, setup),
        done: setup.been(parts[index + 1]?.[0] ?? 'done'),
        opens: setup.been(id) && !busy,
        body: bodies[id],
      }))}
    />
  );
}

/** Its title has the focus as it takes the place of the parts. */
function Works({ children }: { children: ReactNode }) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), []);
  return (
    <section className="space-y-4 rounded-lg border bg-card p-4">
      <h3 ref={heading} tabIndex={-1} className="text-sm font-medium outline-none">
        Your bucket works
      </h3>
      {children}
    </section>
  );
}
