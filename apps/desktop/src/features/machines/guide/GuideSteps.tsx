import { ArrowUpRight } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { CopyField } from '@/components/controls/CopyField';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Muted } from '@/components/text/Muted';
import { Button, buttonVariants } from '@/components/ui/button';
import type { GuideStep } from './clouds/cloud';
import { fill, type Values, waits } from './values';

/** Steps of the guide with the person's values in them, counted on from `from`. */
export function GuideSteps(props: {
  steps: readonly GuideStep[];
  from: number;
  values: Values;
  /** The field and the check of a step that has one. */
  ask: ReactNode;
  check: ReactNode;
}) {
  const { values } = props;
  return (
    <ol className="space-y-5">
      {props.steps.map((step, index) => (
        <NumberedStep
          key={step.title}
          n={props.from + index + 1}
          title={fill(step.title, values)}
          {...(step.line && { line: fill(step.line, values) })}
          action={
            step.open && (
              <ExternalLink
                href={step.open[1]}
                className={buttonVariants({ size: 'xs', variant: 'outline' })}
              >
                {step.open[0]} <ArrowUpRight aria-hidden />
              </ExternalLink>
            )
          }
        >
          {step.commands
            ?.map((command) => fill(command, values))
            .map((command) =>
              waits(command) ? (
                <Muted key={command} size="xs">
                  Give the address first.
                </Muted>
              ) : (
                <Command key={command} value={command} />
              ),
            )}
          {step.trial && <Trial flags={step.trial} />}
          {step.ask && props.ask}
          {step.check && props.check}
        </NumberedStep>
      ))}
    </ol>
  );
}

/** A command, whole when it is long. */
export const Command = ({ value }: { value: string }) => (
  <CopyField multiline={value.length > 60 || value.includes('\n')} value={value} />
);

function Trial({ flags }: { flags: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button
        size="xs"
        variant="ghost"
        className="w-fit"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        Only trying it out?
      </Button>
      {open && (
        <div className="space-y-1">
          <Muted size="xs">
            Add this at the end, and the machine deletes itself after 12 hours of running:
          </Muted>
          <CopyField multiline value={flags} />
        </div>
      )}
    </>
  );
}
