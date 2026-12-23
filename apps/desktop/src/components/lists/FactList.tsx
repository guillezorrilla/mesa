import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** Facts as a name and what it is, one a line; one with nothing to say is left out. */
export function FactList(props: {
  facts: readonly (readonly [name: string, value: ReactNode])[];
  /** Room for names of two words. */
  wide?: boolean;
}) {
  return (
    <dl
      className={cn(
        'grid gap-x-2 gap-y-1',
        props.wide ? 'grid-cols-[5.5rem_minmax(0,1fr)]' : 'grid-cols-[4.5rem_minmax(0,1fr)]',
      )}
    >
      {props.facts
        .filter(([, value]) => value)
        .map(([name, value]) => (
          <div key={name} className="contents">
            <dt className="text-muted-foreground">{name}</dt>
            <dd className="whitespace-pre-wrap break-words">{value}</dd>
          </div>
        ))}
    </dl>
  );
}
