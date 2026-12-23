import type { LucideIcon } from 'lucide-react';
import { useId } from 'react';
import { Muted } from '@/components/text/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';

type Row<Id extends string> = { id: Id; title: string; line?: string; icon?: LucideIcon };

/** A list of things to switch on or off, one a line. */
export function CheckRows<Id extends string>(props: {
  label: string;
  rows: readonly Row<Id>[];
  on: readonly Id[];
  onChange: (on: Id[]) => void;
}) {
  const base = useId();
  const { rows, on } = props;
  return (
    <fieldset className="divide-y rounded-lg border" aria-label={props.label}>
      {rows.map(({ id, title, line, icon: Icon }) => (
        <Label
          key={id}
          htmlFor={`${base}-${id}`}
          className="flex items-start gap-3 px-4 py-3 font-normal leading-normal"
        >
          <Checkbox
            id={`${base}-${id}`}
            data-testid={`check-${id}`}
            className="mt-0.5"
            checked={on.includes(id)}
            onCheckedChange={(checked) =>
              props.onChange(
                rows
                  .map((row) => row.id)
                  .filter((each) => (each === id ? checked === true : on.includes(each))),
              )
            }
          />
          {Icon && <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />}
          <span className="min-w-0">
            {title}
            {line && <Muted size="xs">{line}</Muted>}
          </span>
        </Label>
      ))}
    </fieldset>
  );
}
