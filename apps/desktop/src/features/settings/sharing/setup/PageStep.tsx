import type { ShareGuide } from '@mesa/core';
import { ExternalLink as LinkIcon } from 'lucide-react';
import { CopyField } from '@/components/controls/CopyField';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Muted } from '@/components/text/Muted';
import { buttonVariants } from '@/components/ui/button';
import { MakesList } from './MakesList';
import { StepFoot } from './StepFoot';
import type { BucketSetupState } from './useBucketSetup';
import { WrongNote } from './WrongNote';

/** Words between ** are names on the provider's page. */
function Line({ text }: { text: string }) {
  return text.split('**').map((part, index) =>
    index % 2 ? (
      <strong key={part} className="font-medium text-foreground">
        {part}
      </strong>
    ) : (
      part
    ),
  );
}

/** One page of the provider's: a button that opens it, what to press there, and what to paste. */
export function PageStep(props: { setup: BucketSetupState; guide: ShareGuide }) {
  const { setup, guide } = props;
  const at = guide.steps[setup.page];
  if (!at) return null;
  const last = setup.page === guide.steps.length - 1;
  // A new rule makes no key, so nothing is pasted.
  const ends = last && setup.make === 'rule';
  const next = () => {
    if (ends) void setup.connect();
    else if (last) setup.go('paste');
    else setup.go('make', setup.page + 1);
  };
  return (
    <>
      {setup.page === 0 && <MakesList guide={guide} />}
      <Muted>
        <Line text={at.opens} />
      </Muted>
      <ExternalLink href={at.url} className={buttonVariants()}>
        <LinkIcon aria-hidden /> Open {guide.label}
      </ExternalLink>
      <ol className="grid list-inside list-decimal gap-2 text-sm text-muted-foreground">
        {at.lines.map((line) => (
          <li key={line}>
            <Line text={line} />
          </li>
        ))}
      </ol>
      {at.copy.map(({ label, value }) => (
        <div key={label} className="grid grid-cols-[8rem_1fr] items-center gap-2">
          <Muted>{label}</Muted>
          <CopyField multiline value={value} />
        </div>
      ))}
      {last && <Muted size="xs">{guide.undo}</Muted>}
      {setup.wrong && <WrongNote wrong={setup.wrong} />}
      <StepFoot
        onBack={() => (setup.page ? setup.go('make', setup.page - 1) : setup.go('name'))}
        next={
          ends
            ? setup.busy
              ? 'Checking...'
              : 'Done, check it'
            : last
              ? 'I see the key'
              : 'Done, next step'
        }
        quiet
        busy={setup.busy}
        onNext={next}
      />
    </>
  );
}
