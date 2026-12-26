import { type ReactNode, use } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import {
  DialogClose,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { cn } from '@/lib/utils';
import { useScrollEnds } from '@/lib/window/useScrollEnds';
import { HoldContext } from './useHold';

/** One page of the machine window, in the frame of every dialog: a title that stays, what scrolls, and its buttons. */
export function MachinePage(props: {
  title: string;
  line: string;
  /** Goes to the page before, at the footer's start. */
  onBack?: (() => void) | undefined;
  /** A third way, at the footer's start: Start empty, Undo the copy. */
  aside?: ReactNode;
  /** Said over the buttons. */
  note?: ReactNode;
  /** What went wrong, over the buttons. */
  error?: string | undefined;
  /** What the button that closes the window is called; none where another one leaves. */
  out?: 'Cancel' | 'Close' | 'Not now' | undefined;
  /** The main button, last. */
  foot?: ReactNode;
  children: ReactNode;
}) {
  const { onBack, aside, out } = props;
  const { first } = use(HoldContext);
  const { ref, onScroll, above, below } = useScrollEnds();
  return (
    <>
      <DialogHeader
        className={cn('border-b border-transparent px-6 pt-5 pb-3', above && 'border-border')}
      >
        <DialogTitle>{props.title}</DialogTitle>
        <DialogDescription>{props.line}</DialogDescription>
      </DialogHeader>
      <section
        ref={ref}
        onScroll={onScroll}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: a long page scrolls by the keyboard.
        tabIndex={0}
        aria-label={props.title}
        className="min-h-0 flex-1 overflow-y-auto px-6 py-2 outline-none focus-visible:ring-2 focus-visible:ring-ring/80 focus-visible:ring-inset"
      >
        <div className="space-y-5">{props.children}</div>
      </section>
      {(onBack || aside || out || props.foot) && (
        <DialogFooter
          className={cn(
            'flex-row flex-wrap items-center justify-end border-t border-transparent px-6 pt-4 pb-5',
            below && 'border-border',
          )}
        >
          {props.error && <ErrorLine className="mb-1 basis-full">{props.error}</ErrorLine>}
          {props.note && (
            <div className="mb-1 basis-full text-muted-foreground text-xs">{props.note}</div>
          )}
          {(onBack || aside) && (
            <div className="mr-auto flex gap-2">
              {onBack && (
                <Button variant="outline" onClick={() => first(onBack)}>
                  Back
                </Button>
              )}
              {aside}
            </div>
          )}
          {out && (
            <DialogClose asChild>
              <Button variant="outline">{out}</Button>
            </DialogClose>
          )}
          {props.foot}
        </DialogFooter>
      )}
    </>
  );
}
