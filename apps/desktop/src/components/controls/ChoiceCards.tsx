import { useId } from 'react';
import { Muted } from '@/components/text/Muted';
import { Label } from '@/components/ui/label';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';

/** One of a few choices, each with a line under it. */
export function ChoiceCards<Id extends string>(props: {
  label: string;
  /** None is picked yet when it is undefined. */
  value: Id | undefined;
  choices: readonly (readonly [id: Id, label: string, line?: string])[];
  onChange: (id: Id) => void;
}) {
  const base = useId();
  return (
    <RadioGroup
      aria-label={props.label}
      className="gap-2"
      value={props.value ?? ''}
      onValueChange={(id) => props.onChange(id as Id)}
    >
      {props.choices.map(([id, label, line]) => (
        <Label
          key={id}
          htmlFor={`${base}-${id}`}
          className="flex items-start gap-3 rounded-lg border bg-card/60 px-4 py-2 font-normal leading-normal has-[[data-state=checked]]:border-state-waiting"
        >
          <RadioGroupItem
            data-testid={`choice-${id}`}
            id={`${base}-${id}`}
            value={id}
            className="mt-0.5"
          />
          <span>
            {label}
            {line && <Muted size="xs">{line}</Muted>}
          </span>
        </Label>
      ))}
    </RadioGroup>
  );
}
