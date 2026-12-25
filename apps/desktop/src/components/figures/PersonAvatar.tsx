import { type LucideIcon, User } from 'lucide-react';
import { initials } from '@/lib/text/initials';
import { nameColor } from '@/lib/text/nameColor';
import { cn } from '@/lib/utils';

const SIZES = {
  sm: 'size-5 text-[10px] [&_svg]:size-3',
  md: 'size-6 text-[10px] [&_svg]:size-3.5',
  lg: 'size-7 text-[11px] [&_svg]:size-3.5',
} as const;

/**
 * A person's initials in a small circle, the same color for the same name; a dashed `?` for no one.
 * I am a figure in the text's color, and what an agent wrote has its `icon` in a quiet one.
 */
export function PersonAvatar(props: {
  name?: string | undefined;
  me?: boolean;
  icon?: LucideIcon;
  size?: keyof typeof SIZES;
  className?: string;
}) {
  const { name, me, size = 'sm' } = props;
  const Icon = props.icon ?? (me ? User : undefined);
  const round = cn(
    'inline-grid shrink-0 place-items-center rounded-full',
    SIZES[size],
    props.className,
  );
  if (Icon)
    return (
      <span
        aria-hidden
        className={cn(
          round,
          me ? 'bg-foreground text-background' : 'bg-foreground/10 text-muted-foreground',
        )}
      >
        <Icon />
      </span>
    );
  if (!name)
    return (
      <span
        title="Unassigned"
        className={cn(
          'border border-dashed border-muted-foreground/60 text-muted-foreground',
          round,
        )}
      >
        ?
      </span>
    );
  return (
    <span
      title={name}
      style={{ backgroundColor: nameColor(name) }}
      className={cn('font-semibold text-white', round)}
    >
      {initials(name)}
    </span>
  );
}
