import type { LucideIcon } from 'lucide-react';
import type { ComponentProps } from 'react';
import { cn } from '@/lib/utils';

/** A line's own control at the left of its number, shown while the line is hovered or it has focus. */
export function GutterButton({
  label,
  icon: Icon,
  className,
  ...button
}: Omit<ComponentProps<'button'>, 'aria-label'> & { label: string; icon: LucideIcon }) {
  return (
    <button
      type="button"
      aria-label={label}
      className={cn(
        'ml-0.5 grid size-4 place-items-center rounded-sm opacity-0 group-hover/line:opacity-100 focus-visible:opacity-100',
        className,
      )}
      {...button}
    >
      <Icon aria-hidden className="size-3" />
    </button>
  );
}
