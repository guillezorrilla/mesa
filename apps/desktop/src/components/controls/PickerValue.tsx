import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** How a value reads: its icon, its name, a muted detail after it, and a tag such as "default". */
export type PickerLook = {
  icon?: ReactNode;
  name: string;
  detail?: string | undefined;
  tag?: string | undefined;
};

/** A value in a row, of the field or of its list. */
export function PickerValue({ icon, name, detail, tag }: PickerLook) {
  return (
    <>
      {icon}
      <span className={cn('truncate', detail && 'max-w-full shrink-0')}>{name}</span>
      {detail && <span className="min-w-0 truncate text-muted-foreground text-xs">{detail}</span>}
      {tag && (
        <span className="shrink-0 rounded-sm bg-foreground/6 px-1.5 text-[11px] text-muted-foreground leading-4">
          {tag}
        </span>
      )}
    </>
  );
}
