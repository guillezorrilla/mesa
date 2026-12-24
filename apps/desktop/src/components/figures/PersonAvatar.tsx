import { initials } from '@/lib/text/initials';
import { nameColor } from '@/lib/text/nameColor';
import { cn } from '@/lib/utils';

/**
 * A person's initials in a small circle, the same color for the same name; a dashed `?` for no one.
 */
export function PersonAvatar(props: { name?: string | undefined; className?: string }) {
  const { name } = props;
  if (!name)
    return (
      <span
        title="Unassigned"
        className={cn(
          'inline-grid size-5 shrink-0 place-items-center rounded-full border border-dashed border-muted-foreground/60 text-[10px] text-muted-foreground',
          props.className,
        )}
      >
        ?
      </span>
    );
  return (
    <span
      title={name}
      style={{ backgroundColor: nameColor(name) }}
      className={cn(
        'inline-grid size-5 shrink-0 place-items-center rounded-full text-[10px] font-semibold text-white',
        props.className,
      )}
    >
      {initials(name)}
    </span>
  );
}
