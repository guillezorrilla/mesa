import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { Muted } from '@/components/Muted';
import { cn } from '@/lib/utils';

/** One line of what leaves this Mac with a share, and the control that changes it. */
export function ShareFact(props: {
  icon: LucideIcon;
  tone?: 'good';
  title: string;
  detail: ReactNode;
  control?: ReactNode;
}) {
  const Icon = props.icon;
  return (
    <li className="flex items-center gap-3 px-3 py-2.5">
      <Icon
        aria-hidden
        className={cn(
          'size-4 shrink-0',
          props.tone === 'good' ? 'text-state-idle' : 'text-muted-foreground',
        )}
      />
      <div className="min-w-0 flex-1">
        <p className="text-sm">{props.title}</p>
        <Muted size="xs" className="break-words">
          {props.detail}
        </Muted>
      </div>
      {props.control && <div className="shrink-0">{props.control}</div>}
    </li>
  );
}
