import { type ReactNode, useEffect, useRef } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import type { CompanyGuide } from './useCompanyGuide';

/** One question of the guide: what it asks, what is wrong with the answer, and what to press. */
export function Question(props: {
  guide: CompanyGuide;
  title: string;
  why?: string;
  /** For two columns. */
  wide?: boolean;
  /** What is filled in now: once it changes, what was said of it goes. */
  given?: unknown;
  /** The fields that say themselves what is wrong with them. */
  fields?: readonly string[];
  next: string;
  /** What its button says while it works. */
  working?: string;
  disabled?: boolean;
  /** The step's real button is above, so this one is quiet. */
  quiet?: boolean;
  onNext: () => void;
  /** The other way on: "Not now", "Back" or "Turn it off"; `always` also while it works. */
  other?: { label: string; onClick: () => void; always?: boolean };
  /** Beside the buttons. */
  note?: string | false;
  children?: ReactNode;
}) {
  const { guide, fields = [], other } = props;
  const { wrong, busy } = guide;
  const title = useRef<HTMLHeadingElement>(null);
  // It takes the focus as it opens, so a screen reader starts there.
  // biome-ignore lint/correctness/useExhaustiveDependencies: another title is another question
  useEffect(() => title.current?.focus({ preventScroll: true }), [props.title]);
  const given = JSON.stringify(props.given);
  const before = useRef(given);
  useEffect(() => {
    if (before.current === given) return;
    before.current = given;
    if (wrong) guide.clear();
  });
  return (
    <form
      className={cn('mx-auto grid gap-6', props.wide ? 'max-w-[55rem]' : 'max-w-[35rem]')}
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        props.onNext();
      }}
    >
      <header className="grid gap-1.5">
        <h2
          ref={title}
          tabIndex={-1}
          className="text-balance font-semibold text-2xl tracking-tight outline-none"
        >
          {props.title}
        </h2>
        {props.why && <p className="text-pretty text-muted-foreground">{props.why}</p>}
      </header>
      {/* What is being saved or tried is what is on the screen. */}
      <fieldset disabled={busy} className="grid min-w-0 gap-4 empty:hidden">
        {props.children}
      </fieldset>
      <div aria-live="polite" className="empty:hidden">
        {wrong && !(wrong.field && fields.includes(wrong.field)) && (
          <p role="alert" className="break-words text-destructive text-sm">
            {wrong.message}
          </p>
        )}
      </div>
      <footer className="flex flex-wrap items-center gap-3">
        <Button
          type="submit"
          size="lg"
          variant={props.quiet ? 'outline' : 'default'}
          data-testid="step-next"
          disabled={props.disabled || busy}
        >
          {busy ? (props.working ?? props.next) : props.next}
        </Button>
        {other && (
          <Button
            type="button"
            size="lg"
            variant="outline"
            data-testid="step-other"
            disabled={busy && !other.always}
            onClick={other.onClick}
          >
            {other.label}
          </Button>
        )}
        {wrong?.tried && (
          <Button type="button" size="lg" variant="ghost" onClick={() => guide.next()}>
            Go on without the test
          </Button>
        )}
        {props.note && <p className="text-muted-foreground text-sm">{props.note}</p>}
      </footer>
    </form>
  );
}
