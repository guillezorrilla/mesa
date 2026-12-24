import { ArrowUpRight } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { CopyField } from '@/components/controls/CopyField';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Muted } from '@/components/text/Muted';
import { buttonVariants } from '@/components/ui/button';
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
  const commandsOf = (step: GuideStep) =>
    step.commands?.map((command) => fill(command, values)) ?? [];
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
          {step.limit ? (
            <Limited commands={commandsOf(step)} limit={step.limit} />
          ) : (
            commandsOf(step).map((command) =>
              waits(command) ? (
                <Muted key={command} size="xs">
                  Give the address first.
                </Muted>
              ) : (
                <Command key={command} value={command} />
              ),
            )
          )}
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

/** The command that makes a machine, once it is chosen how long that one may cost money. */
function Limited({ commands, limit }: { commands: readonly string[]; limit: string }) {
  const [runs, setRuns] = useState<'limited' | 'kept'>();
  return (
    <>
      <ChoiceCards
        label="How long it runs"
        value={runs}
        choices={[
          [
            'limited',
            'Delete it after 12 hours',
            'To try it out. After 12 hours of running it deletes itself, with everything on it.',
          ],
          [
            'kept',
            'Keep it until I delete it',
            'It costs money every hour until then, also when you do not use it.',
          ],
        ]}
        onChange={setRuns}
      />
      {runs ? (
        commands.map((command) => (
          <Command
            key={command}
            value={runs === 'limited' ? `${command} \\\n  ${limit}` : command}
          />
        ))
      ) : (
        <Muted size="xs">Choose one, and the command shows here.</Muted>
      )}
    </>
  );
}
