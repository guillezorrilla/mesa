import type { CompanySetup, CompanyStep } from '@mesa/core';
import { Check, X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import type { StepId } from './useCompanyGuide';

const WORDS = { done: '', 'to-do': 'To do', 'not-now': 'Not now', locked: 'Later' } as const;
const partOf = ({ id }: CompanyStep) =>
  id === 'check' ? 'Check' : id === 'macs' || id === 'people' ? 'Send' : 'Decide';

/** Every step with its answer, in three parts. In a narrow window it is one line that opens. */
export function GuideRail(props: {
  setup: CompanySetup;
  step: StepId;
  team?: string;
  onStep: (step: StepId) => void;
  onEveryone: () => void;
  onClose: () => void;
}) {
  const { setup, step } = props;
  const { steps } = setup;
  const [open, setOpen] = useState(false);
  const at = steps.findIndex(({ id }) => id === step);
  return (
    <nav
      aria-label="Steps"
      className="border-b bg-sidebar px-4 py-3 @4xl:border-r @4xl:border-b-0 @4xl:py-5"
    >
      <div className="@4xl:sticky @4xl:top-5">
        <div className="flex items-center gap-2 @4xl:mb-4 @4xl:pl-2">
          <p className="min-w-0 flex-1 font-semibold text-sm">
            <span className="@max-4xl:hidden">Mesa for your company</span>
            <span className="@4xl:hidden">
              {at < 0 ? 'All done' : `Step ${at + 1} of ${steps.length}`}
            </span>
          </p>
          <Button
            type="button"
            size="sm"
            variant="link"
            className="@4xl:hidden"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            {open ? 'Hide the steps' : 'See all steps'}
          </Button>
          <IconButton
            icon={X}
            label="Close. Everything is saved"
            data-testid="company-close"
            onClick={props.onClose}
          />
        </div>
        <div className={cn('@4xl:block', !open && '@max-4xl:hidden')}>
          {props.team && (
            <p className="mb-3 px-2 text-sm">
              For the team {props.team}.{' '}
              <button type="button" className="font-medium underline" onClick={props.onEveryone}>
                Go to everyone's
              </button>
            </p>
          )}
          {['Decide', 'Check', 'Send'].map((part) => (
            <section key={part} aria-label={part} className="mb-4">
              <h3 className="mb-1 px-2 font-medium text-muted-foreground text-xs">{part}</h3>
              <ol>
                {steps.map(
                  (each, index) =>
                    partOf(each) === part && (
                      <li key={each.id}>
                        <StepButton
                          step={each}
                          n={index + 1}
                          current={each.id === step}
                          onClick={() => {
                            setOpen(false);
                            props.onStep(each.id);
                          }}
                        />
                      </li>
                    ),
                )}
              </ol>
            </section>
          ))}
        </div>
      </div>
    </nav>
  );
}

function StepButton(props: {
  step: CompanyStep;
  n: number;
  current: boolean;
  onClick: () => void;
}) {
  const { step, current } = props;
  const done = step.state === 'done';
  return (
    <button
      type="button"
      data-testid={`step-${step.id}`}
      data-state={step.state}
      aria-current={current ? 'step' : undefined}
      disabled={step.state === 'locked'}
      onClick={props.onClick}
      className={cn(
        'flex min-h-12 w-full items-center gap-3 rounded-lg px-2 py-1.5 text-left outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-55',
        current ? 'bg-card shadow-sm' : 'enabled:hover:bg-accent',
      )}
    >
      <span
        aria-hidden
        className={cn(
          'grid size-6 shrink-0 place-items-center rounded-full border border-input text-xs tabular-nums',
          done && 'border-primary bg-primary text-primary-foreground',
        )}
      >
        {done ? <Check className="size-3.5" /> : props.n}
      </span>
      <span className="min-w-0 leading-tight">
        <span className="block font-medium text-sm">{step.title}</span>
        <span className="block break-words text-muted-foreground text-xs">
          {step.answer ?? WORDS[step.state]}
        </span>
      </span>
    </button>
  );
}
