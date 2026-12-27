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
  panelKey?: string;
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
        className="h-[min(48rem,calc(100dvh-2rem))] gap-0 overflow-hidden p-0"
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
            if (event.target !== event.currentTarget) return;
            event.preventDefault();
            props.onSubmit();
          }}
        >
          <div className="flex min-h-0 flex-col gap-3 overflow-y-auto overscroll-contain border-r bg-panel px-5 py-4">
            <DialogTitle>{props.title}</DialogTitle>
            <DialogDescription className="sr-only">{props.description}</DialogDescription>
            {props.left}
          </div>
          <div className="@container grid min-h-0 min-w-0 grid-rows-[minmax(0,1fr)_auto]">
            <div
              key={props.panelKey}
              className="min-h-0 overflow-y-auto overscroll-contain py-5 pr-12 pl-6"
            >
              {props.children}
            </div>
            {(props.footer || props.buttons) && (
              <div className="flex flex-wrap items-center gap-1.5 border-t bg-panel px-6 py-3">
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
