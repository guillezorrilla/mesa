import { ChevronDown, ChevronRight, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { useKept } from '@/lib/keptValue';
import { cn } from '@/lib/utils';

/**
 * A group of the Sessions tab: a name that stays at the top while its rows scroll under it, and
 * folds them; whether it is folded is remembered. `folded` is what its header shows then.
 */
export function SidebarGroup(props: {
  name: string;
  icon: LucideIcon;
  folded?: ReactNode;
  /** Buttons at the header's end; the ones for its rows take `open`. */
  actions?: (open: boolean) => ReactNode;
  className?: string;
  children: ReactNode;
}) {
  const { name, icon: Icon } = props;
  const [kept, keep] = useKept(`mesa.sidebar.group.${name.toLowerCase()}`);
  const open = kept !== 'folded';
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <section aria-label={name} data-testid="sidebar-group" className={props.className}>
      <div className="sticky top-0 z-20 flex h-9 items-center gap-1 bg-[color-mix(in_oklch,var(--card)_50%,var(--background))] px-1">
        <button
          type="button"
          aria-expanded={open}
          className={cn(
            'flex min-w-0 items-center gap-2 rounded-md p-1 text-left font-semibold text-[13px] hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
            !open && props.folded && 'shrink-0',
          )}
          onClick={() => keep(open ? 'folded' : undefined)}
        >
          <Chevron aria-hidden className="size-3 shrink-0 text-muted-foreground" />
          <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          <h2 className="truncate">{name}</h2>
        </button>
        {!open && props.folded}
        <span className="ml-auto flex shrink-0 items-center">{props.actions?.(open)}</span>
      </div>
      {open && props.children}
    </section>
  );
}
