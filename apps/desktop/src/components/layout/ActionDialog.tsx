import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { Button } from '../ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../ui/dialog';

const WIDTH = {
  wide: 'sm:max-w-lg',
  list: 'sm:max-w-[640px]',
  split: 'sm:max-w-[min(1080px,calc(100%-2rem))]',
};

/**
 * The frame every Board dialog shares: modal (Escape or a click outside cancels), a title and a
 * description, the dialog's own fields, and a footer with Cancel and its submit, which is
 * disabled while an action runs or the fields are not ready. It is one form, so Enter in a text
 * field submits and `onSubmit` reads the fields from it. It fits the window: fields too tall for it
 * scroll between the title and the buttons. `split` is its widest size, about 1080 px, for a
 * two-pane form whose children draw their own panes edge to edge between ruled header and footer.
 */
export function ActionDialog(props: {
  testId: string;
  title: ReactNode;
  description: ReactNode;
  /** Wider than the usual 448 px: `wide` is 512, `list` 640, for rows. */
  size?: 'wide' | 'list' | 'split';
  /** A line at the footer's start, beside the buttons. */
  note?: ReactNode;
  submit: {
    label: ReactNode;
    testId: string;
    disabled: boolean;
    variant?: 'default' | 'destructive';
  };
  onSubmit: (form: HTMLFormElement) => void;
  onCancel: () => void;
  /** What its Cancel is called. */
  cancel?: string;
  /** Nothing is left to do or undo, so its one button closes it. */
  finished?: boolean;
  returnFocus?: HTMLElement | null;
  children?: ReactNode;
}) {
  const { submit, size } = props;
  const split = size === 'split';
  return (
    <Dialog open onOpenChange={(open) => !open && props.onCancel()}>
      <DialogContent
        data-testid={props.testId}
        className={cn(
          'max-h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)]',
          size ? WIDTH[size] : 'sm:max-w-md',
          split && 'gap-0 p-0',
        )}
        // The first Escape in a search field empties it, as it does everywhere.
        onEscapeKeyDown={(event) => {
          const at = event.target;
          if (at instanceof HTMLInputElement && at.type === 'search' && at.value)
            event.preventDefault();
        }}
        onCloseAutoFocus={
          props.returnFocus
            ? (event) => {
                event.preventDefault();
                props.returnFocus?.focus();
              }
            : undefined
        }
      >
        <DialogHeader className={cn(split && 'border-b px-6 py-4')}>
          <DialogTitle>{props.title}</DialogTitle>
          <DialogDescription>{props.description}</DialogDescription>
        </DialogHeader>
        <form
          className={cn(
            'grid min-h-0 min-w-0 grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)_auto]',
            !split && 'gap-4',
          )}
          onSubmit={(e) => {
            e.preventDefault();
            props.onSubmit(e.currentTarget);
          }}
        >
          {/* Taller fields scroll here, so the title and the buttons stay in the window. */}
          <div
            className={cn(
              'grid min-h-0 grid-cols-[minmax(0,1fr)] content-start overflow-y-auto',
              !split && '-mx-6 -my-1 gap-4 px-6 py-1',
            )}
          >
            {props.children}
          </div>
          <DialogFooter className={cn(split && 'items-center border-t px-6 py-4')}>
            {props.note && (
              <p className="mr-auto flex items-center gap-2 text-xs text-muted-foreground">
                {props.note}
              </p>
            )}
            {!props.finished && (
              <Button type="button" variant="outline" onClick={props.onCancel}>
                {props.cancel ?? 'Cancel'}
              </Button>
            )}
            <Button
              type="submit"
              variant={submit.variant ?? 'default'}
              data-testid={submit.testId}
              disabled={submit.disabled}
            >
              {submit.label}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
