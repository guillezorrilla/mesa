import type { ReactNode, SyntheticEvent } from 'react';
import { Spinner } from '@/components/status/Spinner';
import { cn } from '@/lib/utils';
import { useScrollEnds } from '@/lib/window/useScrollEnds';
import { useTypedGuard } from '@/lib/window/useTypedGuard';
import { ErrorLine } from '../status/ErrorLine';
import { Button } from '../ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  type DialogSize,
  DialogTitle,
} from '../ui/dialog';

/**
 * The frame every Board dialog shares: modal (Escape or a click outside cancels, but not a `setup`), a title and a
 * description, the dialog's own fields, and a footer with Cancel and its submit, which is
 * disabled while an action runs or the fields are not ready. It is one form, so Enter in a text
 * field submits and `onSubmit` reads the fields from it. It fits the window: fields too tall for it
 * scroll between the title and the buttons, with a rule where something is hidden. Leaving with
 * something typed asks first.
 */
export function ActionDialog(
  props: {
    testId: string;
    title: ReactNode;
    description: ReactNode;
    /** `small` unless told; `window` has its two rules always, for columns that scroll by themselves. */
    size?: DialogSize;
    /** What went wrong, over the buttons. */
    error?: ReactNode;
    /** A third way out, far from the others: Delete, Remove. */
    aside?: ReactNode;
    /** A line at the footer's start, beside the buttons. */
    note?: ReactNode;
    submit: {
      label: ReactNode;
      testId: string;
      disabled: boolean;
      variant?: 'default' | 'destructive';
    };
    onCancel: () => void;
    /** What its Cancel is called. */
    cancel?: string;
    /** It has steps or keeps track of something: Escape and a click outside do not close it. */
    setup?: boolean;
    /** Something other than text was filled in, so leaving asks. */
    dirty?: boolean;
    /** What is typed is kept for next time, so leaving asks nothing. */
    kept?: boolean;
    returnFocus?: HTMLElement | null;
    children?: ReactNode;
  } & (
    | { onSubmit: (form: HTMLFormElement) => void; finished?: boolean }
    /** A panel whose children own their forms has just a Close button. */
    | { onSubmit?: never; finished: true }
  ),
) {
  const Wrapper = props.onSubmit ? 'form' : 'div';
  const { submit, size = 'small' } = props;
  const framed = size === 'window';
  const guard = useTypedGuard(() => Boolean(props.dirty), props.setup);
  const { ref, onScroll, above, below } = useScrollEnds();
  const cancel = () => guard.leave(props.onCancel);
  const working =
    submit.disabled && typeof submit.label === 'string' && submit.label.endsWith('...');
  return (
    <Dialog open onOpenChange={(open) => !open && cancel()}>
      <DialogContent
        data-testid={props.testId}
        size={size}
        className="max-h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)] gap-0 p-0"
        setup={props.setup}
        {...(props.kept ? {} : guard.watch)}
        // The first Escape in a search field empties it, and in a saved one puts its text back.
        onEscapeKeyDown={(event) => {
          const at = event.target;
          if (at instanceof HTMLElement && at.dataset.changed) event.preventDefault();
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
        <DialogHeader
          className={cn(
            'border-b border-transparent px-6 pt-5 pb-3',
            (framed || above) && 'border-border',
          )}
        >
          <DialogTitle>{props.title}</DialogTitle>
          <DialogDescription>{props.description}</DialogDescription>
        </DialogHeader>
        <Wrapper
          className="grid min-h-0 min-w-0 grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)_auto]"
          onSubmit={(e: SyntheticEvent<HTMLElement>) => {
            // A nested dialog's form submits through its React portal.
            if (e.target !== e.currentTarget || !(e.currentTarget instanceof HTMLFormElement))
              return;
            e.preventDefault();
            props.onSubmit?.(e.currentTarget);
          }}
        >
          {/* Taller fields scroll here, so the title and the buttons stay in the window. */}
          <div
            ref={ref}
            onScroll={onScroll}
            className={cn(
              'grid min-h-0 grid-cols-[minmax(0,1fr)] content-start overflow-y-auto',
              !framed && 'gap-4 px-6 py-1',
            )}
          >
            {props.children}
          </div>
          <DialogFooter
            className={cn(
              'flex-row flex-wrap items-center justify-end border-t border-transparent px-6 pt-4 pb-5',
              (framed || below) && 'border-border',
            )}
          >
            {props.error && <ErrorLine className="mb-1 basis-full">{props.error}</ErrorLine>}
            {props.aside && <div className="mr-auto">{props.aside}</div>}
            {props.note && (
              <p className="mr-auto flex items-center gap-2 text-xs text-muted-foreground">
                {props.note}
              </p>
            )}
            {!props.finished && (
              <Button type="button" variant="outline" onClick={cancel}>
                {props.cancel ?? 'Cancel'}
              </Button>
            )}
            <Button
              type={props.onSubmit ? 'submit' : 'button'}
              onClick={props.onSubmit ? undefined : cancel}
              variant={submit.variant ?? 'default'}
              data-testid={submit.testId}
              disabled={submit.disabled}
            >
              {working && <Spinner />}
              {submit.label}
            </Button>
          </DialogFooter>
        </Wrapper>
        {guard.ask}
      </DialogContent>
    </Dialog>
  );
}
