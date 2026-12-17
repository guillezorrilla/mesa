import type { ReactNode } from 'react';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';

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
}) {
  return (
    <Dialog open onOpenChange={(open) => !open && props.onCancel()}>
      <DialogContent
        data-testid={props.testId}
        className="h-[min(42rem,calc(100dvh-2rem))] gap-0 overflow-hidden p-0 sm:max-w-[min(55rem,calc(100%-2rem))]"
      >
        <form
          className="grid min-h-0 grid-cols-[minmax(11rem,16rem)_minmax(0,1fr)]"
          onSubmit={(event) => {
            event.preventDefault();
            props.onSubmit();
          }}
        >
          <div className="flex min-h-0 flex-col gap-4 overflow-y-auto border-r bg-card p-5">
            <DialogTitle>{props.title}</DialogTitle>
            <DialogDescription className="sr-only">{props.description}</DialogDescription>
            {props.left}
          </div>
          <div className="grid min-h-0 grid-rows-[minmax(0,1fr)_auto]">
            <div className="min-h-0 overflow-y-auto p-6 pr-12">{props.children}</div>
            {props.footer && (
              <div className="flex flex-wrap items-center gap-2 border-t px-6 py-3">
                {props.footer}
              </div>
            )}
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
