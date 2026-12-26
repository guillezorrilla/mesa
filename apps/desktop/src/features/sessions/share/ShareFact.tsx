import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';

/** One line of what is in a share, sent or received, and the control that changes it. */
export function ShareFact(props: {
  icon: LucideIcon;
  tone?: 'good';
  title: ReactNode;
  detail?: ReactNode;
  control?: ReactNode;
  /** Its icon beside the title, for a row of several lines. */
  top?: boolean;
  /** Under the detail. */
  children?: ReactNode;
}) {
  const Icon = props.icon;
  return (
    <li className="flex items-center gap-3 px-3 py-2.5">
      <Icon
        aria-hidden
        className={cn(
          'size-4 shrink-0',
          props.top && 'mt-0.5 self-start',
          props.tone === 'good' ? 'text-state-idle' : 'text-muted-foreground',
        )}
      />
      <div className="min-w-0 flex-1">
        <p className="break-words text-sm">{props.title}</p>
        {props.detail && (
          <Muted size="xs" className="break-words">
            {props.detail}
          </Muted>
        )}
        {props.children}
      </div>
      {props.control && <div className="shrink-0">{props.control}</div>}
    </li>
  );
}
