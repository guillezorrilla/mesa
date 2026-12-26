import { Search } from 'lucide-react';
import type { ReactNode, Ref } from 'react';
import { AS_TYPED } from '@/lib/text/asTyped';
import { cn } from '@/lib/utils';

/** A search field that fits the head of a list. */
export function FilterField(props: {
  label: string;
  placeholder: string;
  value: string;
  onChange: (value: string) => void;
  /** The input, for a key that goes to it. */
  ref?: Ref<HTMLInputElement>;
  /** Shown at its end while it is empty, as the key that goes to it. */
  hint?: ReactNode;
  className?: string;
}) {
  return (
    <label
      className={cn(
        'flex min-w-0 flex-1 items-center gap-2 rounded-md border border-input bg-background px-2 py-1 focus-within:ring-2 focus-within:ring-ring/80',
        props.className,
      )}
    >
      <Search aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
      <input
        {...AS_TYPED}
        ref={props.ref}
        type="search"
        aria-label={props.label}
        className="min-w-0 flex-1 bg-transparent text-sm placeholder:text-muted-foreground focus:outline-none"
        placeholder={props.placeholder}
        value={props.value}
        onChange={(event) => props.onChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key !== 'Escape' || !props.value) return;
          // It clears the search alone, not the dialog around it too.
          event.stopPropagation();
          props.onChange('');
        }}
      />
      {!props.value && props.hint}
    </label>
  );
}
