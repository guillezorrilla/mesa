import type { LucideIcon } from 'lucide-react';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { cn } from '@/lib/utils';

export type Pick = {
  key: string;
  title: string;
  detail?: string;
  icon?: LucideIcon;
  hint?: string;
};

/** Rows to tick, with one tick for all of them on top. */
export function PickList(props: {
  /** Names it, and starts the ids of its boxes. */
  id: string;
  label: string;
  all: string;
  items: readonly Pick[];
  picked: readonly string[];
  onPick: (picked: string[]) => void;
}) {
  const { id, items, picked } = props;
  const count = items.filter((item) => picked.includes(item.key)).length;
  const every = count === items.length;
  const others = picked.filter((key) => !items.some((item) => item.key === key));
  return (
    <div className="overflow-hidden rounded-lg border bg-card">
      {items.length > 1 && (
        <div className="flex items-center border-b bg-muted/40 pl-3">
          <Checkbox
            id={`${id}-all`}
            checked={every || (count > 0 && 'indeterminate')}
            onCheckedChange={() =>
              props.onPick(every ? others : [...others, ...items.map((item) => item.key)])
            }
          />
          <Label htmlFor={`${id}-all`} className="flex-1 px-3 py-2.5 text-[13px]">
            {props.all}
          </Label>
          <span className="pr-3 text-xs text-muted-foreground tabular-nums">
            {count} of {items.length}
          </span>
        </div>
      )}
      <ul aria-label={props.label} className="max-h-72 overflow-y-auto py-1">
        {items.map(({ key, title, detail, hint, icon: Icon }, at) => (
          <li
            key={key}
            className="flex items-start pl-3 hover:bg-accent/50 has-[:focus-visible]:bg-accent/50"
          >
            <Checkbox
              id={`${id}-${key}`}
              // A key may hold a space, which would end the id here.
              aria-describedby={detail && `${id}-why-${at}`}
              className={detail ? 'mt-2.5' : 'mt-2'}
              checked={picked.includes(key)}
              onCheckedChange={() =>
                props.onPick(
                  picked.includes(key) ? picked.filter((own) => own !== key) : [...picked, key],
                )
              }
            />
            <Label
              htmlFor={`${id}-${key}`}
              title={hint ?? title}
              className={cn(
                'flex min-w-0 flex-1 items-start gap-2.5 px-3 font-normal leading-5',
                detail ? 'py-2' : 'py-1.5',
              )}
            >
              {Icon && (
                <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
              )}
              <span className="min-w-0 flex-1">
                <span className="block truncate">{title}</span>
                {detail && (
                  <span
                    id={`${id}-why-${at}`}
                    className="block break-words text-xs text-muted-foreground"
                  >
                    {detail}
                  </span>
                )}
              </span>
            </Label>
          </li>
        ))}
      </ul>
    </div>
  );
}
