import { type LucideIcon, TriangleAlert } from 'lucide-react';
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
  const Icon = props.alert ? TriangleAlert : props.icon;
  return (
    <div className="flex min-h-full flex-col items-center justify-center gap-2 px-6 py-3 text-center font-sans">
      {Icon && (
        <Icon
          aria-hidden
          className={props.alert ? 'size-6 text-state-failed' : 'size-6 text-muted-foreground'}
        />
      )}
      {(props.title || props.alert) && (
        <h3 className="font-medium text-base">{props.title ?? 'This did not load'}</h3>
      )}
      {props.alert ? (
        <p role="alert" className="max-w-sm text-muted-foreground text-sm">
          {props.message}
        </p>
      ) : (
        <Muted className="max-w-sm">{props.message}</Muted>
      )}
      {props.action && (
        <div className="mt-2 flex flex-wrap justify-center gap-2">{props.action}</div>
      )}
    </div>
  );
}
