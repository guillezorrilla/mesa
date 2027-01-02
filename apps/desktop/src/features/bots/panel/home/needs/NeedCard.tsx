import { ChevronDown, ChevronRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { AgoTime } from '@/components/figures/AgoTime';
import { Button } from '@/components/ui/button';

/**
 * One thing that waits on the person, as the other rows of Home are: a mark, what it is about and
 * how old, then under its title the question and its answers. What more there is to read opens under
 * them (DetailsButton).
 */
export function NeedCard(props: {
  /** Its accessible name. */
  label: string;
  title: ReactNode;
  /** In place of the accent dot, for what is asked for later, not now. */
  mark?: ReactNode;
  at?: string;
  /** In place of its age. */
  aside?: string;
  children: ReactNode;
}) {
  return (
    <article aria-label={props.label} data-testid="need-card" className="text-sm">
      <header className="flex min-w-0 items-start gap-2.5 py-1.5 text-muted-foreground leading-5 [&>svg]:mt-0.5 [&>svg]:size-4 [&>svg]:shrink-0">
        {props.mark ?? (
          <span className="flex h-5 w-4 shrink-0 items-center justify-center">
            <span
              role="img"
              aria-label="Needs you"
              className="size-2 rounded-full bg-state-waiting"
            />
          </span>
        )}
        <span className="flex min-w-0 flex-1 items-center gap-2">{props.title}</span>
        {props.aside && <span className="shrink-0 text-xs leading-5">{props.aside}</span>}
        {props.at && <AgoTime at={props.at} />}
      </header>
      <div className="grid grid-cols-[minmax(0,1fr)] gap-2.5 pb-1 pl-6.5">{props.children}</div>
    </article>
  );
}

/** Opens and closes what more there is to read, beside the answers. */
export function DetailsButton(props: { open: boolean; onToggle: () => void }) {
  const Chevron = props.open ? ChevronDown : ChevronRight;
  return (
    <Button
      type="button"
      size="xs"
      variant="ghost"
      aria-expanded={props.open}
      className="text-muted-foreground"
      onClick={props.onToggle}
    >
      Details <Chevron aria-hidden />
    </Button>
  );
}

/** What a row of Needs you is called, as an item's title is drawn. */
export const NeedTitle = ({ children }: { children: ReactNode }) => (
  <span className="truncate text-foreground">{children}</span>
);
