import { useId } from 'react';
import { Muted } from '@/components/text/Muted';
import { Label } from '@/components/ui/label';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { cn } from '@/lib/utils';

/** A choice in a card, around its radio or as a button that is pressed. Only the picked one has the colour: hover and keyboard focus stay grey. */
export const CHOICE_CARD =
  'rounded-lg border bg-card/60 px-4 has-[[data-state=checked]]:border-primary has-[[data-state=checked]]:bg-picked/50 aria-pressed:border-primary aria-pressed:bg-picked/50';

/** One of a few choices, each with a line under it. */
export function ChoiceCards<Id extends string>(props: {
  label: string;
  /** None is picked yet when it is undefined. */
  value: Id | undefined;
  choices: readonly (readonly [id: Id, label: string, line?: string])[];
  /** The choices that cannot be picked now; their line says why. */
  off?: readonly Id[];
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
          className={cn(
            CHOICE_CARD,
            props.off?.includes(id) && 'cursor-not-allowed opacity-60',
            'flex items-start gap-3 py-2 font-normal leading-normal has-[[data-state=unchecked]]:hover:bg-accent',
          )}
        >
          <RadioGroupItem
            data-testid={`choice-${id}`}
            id={`${base}-${id}`}
            value={id}
            disabled={props.off?.includes(id)}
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
