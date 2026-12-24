import type { ReactNode } from 'react';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Muted } from '@/components/text/Muted';
import { Command } from '../Command';
import { OutLink } from '../OutLink';
import type { GuideStep } from './clouds/cloud';
import { fill, type Values, waits } from './values';

/** Steps of the guide with the person's values in them, counted on from `from`. */
export function GuideSteps(props: {
  steps: readonly GuideStep[];
  from: number;
  values: Values;
  /** The field of a step that has one. */
  ask: ReactNode;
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
            step.open && <OutLink size="xs" link={{ label: step.open[0], url: step.open[1] }} />
          }
        >
          {commandsOf(step).map((command) =>
            waits(command) ? (
              <Muted key={command} size="xs">
                Give the address first.
              </Muted>
            ) : (
              <Command key={command} value={command} />
            ),
          )}
          {step.ask && props.ask}
        </NumberedStep>
      ))}
    </ol>
  );
}
