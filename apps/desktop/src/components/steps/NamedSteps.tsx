import { cn } from '@/lib/utils';

/** The named steps of a setup, with those up to `current` (from 0) marked. */
export function NamedSteps(props: { steps: readonly string[]; current: number }) {
  return (
    <ol className="flex gap-2 text-xs" aria-label="Steps">
      {props.steps.map((title, index) => (
        <li
          key={title}
          aria-current={index === props.current ? 'step' : undefined}
          className={cn(
            'flex-1 border-t-2 pt-1',
            index <= props.current ? 'border-primary text-foreground' : 'text-muted-foreground',
          )}
        >
          {index + 1}. {title}
        </li>
      ))}
    </ol>
  );
}
