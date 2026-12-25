import { ArrowLeft } from 'lucide-react';
import { type ReactNode, use } from 'react';
import { Button } from '@/components/ui/button';
import { DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { HoldContext } from './useHold';

/** One page of the machine window: a title that stays, what scrolls, and its buttons at the end. */
export function MachinePage(props: {
  title: string;
  line: string;
  onBack?: (() => void) | undefined;
  foot?: ReactNode;
  children: ReactNode;
}) {
  const { onBack } = props;
  const { first } = use(HoldContext);
  return (
    <>
      <div className="flex items-start gap-2 border-b py-4 pr-12 pl-6">
        {onBack && (
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Back"
            className="-mt-1.5 -ml-2"
            onClick={() => first(onBack)}
          >
            <ArrowLeft aria-hidden />
          </Button>
        )}
        <div className="min-w-0 space-y-1">
          <DialogTitle>{props.title}</DialogTitle>
          <DialogDescription>{props.line}</DialogDescription>
        </div>
      </div>
      <section
        // biome-ignore lint/a11y/noNoninteractiveTabindex: a long page scrolls by the keyboard.
        tabIndex={0}
        aria-label={props.title}
        className="min-h-0 flex-1 space-y-5 overflow-y-auto px-6 py-5 outline-none focus-visible:ring-2 focus-visible:ring-ring/80 focus-visible:ring-inset"
      >
        {props.children}
      </section>
      {props.foot && <div className="space-y-3 border-t px-6 py-4">{props.foot}</div>}
    </>
  );
}
