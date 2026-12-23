import { CircleCheck, LoaderCircle } from 'lucide-react';
import { type ReactNode, useEffect, useRef } from 'react';
import { StepFoot } from '@/components/StepFoot';
import { Button } from '@/components/ui/button';
import { StepTitle } from './StepTitle';
import type { CompanyGuide } from './useCompanyGuide';

/** One step of the guide: its question, what it asks, what is wrong or works, and Continue. */
export function GuideStep(props: {
  guide: CompanyGuide;
  title: string;
  /** What is filled in now: once it changes, what was said of it goes. */
  given: unknown;
  /** The fields that say themselves what is wrong with them. */
  fields?: readonly string[];
  next?: string;
  disabled?: boolean;
  busy?: boolean;
  /** What is said while the try goes on. */
  trying?: string;
  onSubmit: () => void;
  children: ReactNode;
}) {
  const { guide, fields = [] } = props;
  const { wrong, works, busy } = guide;
  const given = JSON.stringify(props.given);
  const before = useRef(given);
  useEffect(() => {
    if (before.current === given) return;
    before.current = given;
    if (wrong) guide.changed();
  });
  return (
    <form
      className="grid gap-4"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        // What works was read, so it only goes on.
        if (works) guide.next();
        else props.onSubmit();
      }}
    >
      <StepTitle>{props.title}</StepTitle>
      {/* What is being saved or tried is what is on the screen. */}
      <fieldset disabled={props.busy || busy !== undefined} className="contents">
        {props.children}
      </fieldset>
      <div aria-live="polite" className="empty:hidden">
        {busy === 'trying' && (
          <p className="flex items-center gap-2 text-sm">
            <LoaderCircle aria-hidden className="size-4 shrink-0 animate-spin" />
            <span className="flex-1">{props.trying ?? 'Trying it...'}</span>
            <Button type="button" size="sm" variant="ghost" onClick={guide.next}>
              Skip the test
            </Button>
          </p>
        )}
        {works && (
          <p data-testid="step-works" className="flex items-center gap-2 text-sm">
            <CircleCheck aria-hidden className="size-4 shrink-0 text-state-idle" />
            {works.part === 'library' ? works.message : 'It works. Opening the next step...'}
          </p>
        )}
        {wrong && !(wrong.field && fields.includes(wrong.field)) && (
          <div className="flex items-start justify-between gap-3 text-sm">
            <p role="alert" className="min-w-0 break-words text-destructive">
              {wrong.message}
            </p>
            {wrong.tried && (
              <Button type="button" size="sm" variant="outline" onClick={guide.next}>
                Go on without the test
              </Button>
            )}
          </div>
        )}
      </div>
      <StepFoot
        onBack={guide.back}
        next={props.next ?? 'Continue'}
        busy={props.busy || busy !== undefined || (works && works.part !== 'library')}
        disabled={props.disabled}
      />
    </form>
  );
}
