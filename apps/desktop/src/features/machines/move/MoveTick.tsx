import { Muted } from '@/components/text/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';

/** A row the person ticks. */
export function MoveTick(props: {
  id: string;
  title: string;
  line?: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <Label
      htmlFor={props.id}
      className="flex items-start gap-3 px-4 py-3 font-normal leading-normal hover:bg-accent"
    >
      <Checkbox
        id={props.id}
        checked={props.on}
        onCheckedChange={(to) => props.onChange(to === true)}
        className="mt-0.5"
      />
      <span className="min-w-0 space-y-0.5">
        <span className="block break-words font-medium">{props.title}</span>
        {props.line && (
          <Muted size="xs" className="break-words">
            {props.line}
          </Muted>
        )}
      </span>
    </Label>
  );
}
