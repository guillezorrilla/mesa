import { ChevronDown, type LucideIcon } from 'lucide-react';
import { type ReactNode, useId } from 'react';
import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';

/** One part of the project's Settings: its name and what it holds, opened by its parent. */
export function SettingsFold(props: {
  id: string;
  icon: LucideIcon;
  title: string;
  summary?: string;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  const { icon: Icon, open } = props;
  const content = useId();
  return (
    <section aria-label={props.title} className="rounded-lg border">
      <h3>
        <button
          type="button"
          data-testid={`project-settings-${props.id}`}
          aria-expanded={open}
          aria-controls={open ? content : undefined}
          className="flex h-11 w-full items-center gap-3 rounded-lg px-4 text-left hover:bg-accent/40 focus-visible:outline-2 focus-visible:outline-ring"
          onClick={props.onToggle}
        >
          <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          <span className="flex-1 font-medium text-sm">{props.title}</span>
          {props.summary && <Muted size="xs">{props.summary}</Muted>}
          <ChevronDown
            aria-hidden
            className={cn(
              'size-4 shrink-0 text-muted-foreground transition-transform motion-reduce:transition-none',
              open && 'rotate-180',
            )}
          />
        </button>
      </h3>
      {open && (
        <div id={content} className="border-t p-4">
          {props.children}
        </div>
      )}
    </section>
  );
}
