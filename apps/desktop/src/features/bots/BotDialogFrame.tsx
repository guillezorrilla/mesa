import type { ReactNode } from 'react';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { useTypedGuard } from '@/lib/window/useTypedGuard';

/**
 * The frame of New bot and Edit bot: one form in two columns, what the bot is at the left and its
 * settings at the right, which scroll over their own footer.
 */
export function BotDialogFrame(props: {
  testId: string;
  title: string;
  /** What the dialog does, for a screen reader. */
  description: string;
  left: ReactNode;
  /** None where there is no bot to act on yet. */
  footer?: ReactNode;
  onSubmit: () => void;
  onCancel: () => void;
  children: ReactNode;
  /** Something other than text changed. */
  dirty?: boolean;
  /** Hands out the way out that asks first. */
  buttons?: (cancel: () => void) => ReactNode;
}) {
  const guard = useTypedGuard(() => Boolean(props.dirty));
  const cancel = () => guard.leave(props.onCancel);
  return (
    <Dialog open onOpenChange={(open) => !open && cancel()}>
      <DialogContent
        setup
        data-testid={props.testId}
        {...guard.watch}
        size="window"
        className="h-[min(42rem,calc(100dvh-2rem))] gap-0 overflow-hidden p-0"
      >
        <form
          className="grid min-h-0 grid-cols-[minmax(11rem,16rem)_minmax(0,1fr)]"
          onKeyDown={(event) => {
            if (
              event.key === 'Enter' &&
              event.target instanceof HTMLInputElement &&
              event.target.type === 'search'
            )
              event.preventDefault();
          }}
          onSubmit={(event) => {
            event.preventDefault();
            props.onSubmit();
          }}
        >
          <div className="flex min-h-0 flex-col gap-4 overflow-y-auto border-r bg-panel p-5">
            <DialogTitle>{props.title}</DialogTitle>
            <DialogDescription className="sr-only">{props.description}</DialogDescription>
            {props.left}
          </div>
          <div className="grid min-h-0 grid-rows-[minmax(0,1fr)_auto]">
            <div className="min-h-0 overflow-y-auto p-6 pr-12">{props.children}</div>
            {(props.footer || props.buttons) && (
              <div className="flex flex-wrap items-center gap-2 border-t px-6 py-3">
                {props.footer}
                {props.buttons?.(cancel)}
              </div>
            )}
          </div>
        </form>
        {guard.ask}
      </DialogContent>
    </Dialog>
  );
}
