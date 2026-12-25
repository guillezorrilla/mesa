import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { Muted } from '../text/Muted';

/**
 * A list's state in the middle of its space: loading or empty in a muted line, with a quiet icon and a
 * short title over it for a whole screen; a failure as an alert; and an optional action under it.
 */
export function CenteredState(props: {
  message: ReactNode;
  icon?: LucideIcon;
  title?: ReactNode;
  alert?: boolean;
  action?: ReactNode;
}) {
  const Icon = props.icon;
  return (
    <div className="flex min-h-full flex-col items-center justify-center gap-3 p-6 text-center font-sans">
      {Icon && <Icon aria-hidden className="size-8 text-muted-foreground/60" />}
      {props.title && <p className="font-medium text-base">{props.title}</p>}
      {props.alert ? (
        <p role="alert" className="max-w-md text-xs text-state-failed">
          {props.message}
        </p>
      ) : (
        <Muted className="max-w-sm">{props.message}</Muted>
      )}
      {props.action}
    </div>
  );
}
