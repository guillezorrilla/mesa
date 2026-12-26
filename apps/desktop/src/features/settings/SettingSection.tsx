import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';

/** A titled group of rows; it hides itself while a search matches none of them. */
export function SettingSection(props: {
  id: string;
  title: string;
  description: string;
  /** The small label over the rows, with its icon. */
  group?: string;
  groupIcon?: LucideIcon;
  /** One line under the rows, about all of them. */
  note?: ReactNode;
  children: ReactNode;
}) {
  const GroupIcon = props.groupIcon;
  return (
    <section
      id={`settings-${props.id}`}
      aria-label={props.title}
      className="scroll-mt-4 space-y-3 [&:not(:has([data-setting-row]:not([hidden])))]:hidden"
    >
      <div>
        <h3 className="text-base font-medium">{props.title}</h3>
        <Muted size="xs">{props.description}</Muted>
      </div>
      {props.group && (
        <Muted size="xs" className="flex items-center gap-2 font-medium">
          {GroupIcon && <GroupIcon aria-hidden className="size-3.5" />}
          {props.group}
        </Muted>
      )}
      <div className="rounded-lg border bg-card/60 [&>[data-setting-row]:not([hidden])~[data-setting-row]]:border-t">
        {props.children}
      </div>
      {props.note && <Muted size="xs">{props.note}</Muted>}
    </section>
  );
}
