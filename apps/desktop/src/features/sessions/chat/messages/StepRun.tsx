import type { ChatRun, ChatStepLine } from '@mesa/core';
import { ChevronRight } from 'lucide-react';
import { use } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { ChatReading, useRowChoice } from '../reading/reading';
import { ThinkingBlock } from '../work/ThinkingBlock';
import { ToolRow } from '../work/ToolRow';
import { MessageTime } from './MessageTime';
import { PathText } from './PathText';

/** Retain the plain summary and linked paths of older, summary-only conversations. */
function Summary({ run }: { run: ChatRun }) {
  const [open, setOpen] = useRowChoice(run.id, use(ChatReading).settings.steps);
  return (
    <details className="group" open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary className="inline-flex cursor-pointer list-none items-center gap-1.5 rounded-md hover:text-foreground [&::-webkit-details-marker]:hidden">
        <ChevronRight
          aria-hidden
          className="size-3.5 motion-safe:transition-transform group-open:rotate-90"
        />
        {run.text}
      </summary>
      <ol className="mt-1.5 ml-5 grid gap-1 font-mono text-xs">
        {run.steps.map((step) => (
          <li
            key={step.id}
            title={step.line}
            className={cn(
              'truncate',
              step.script && 'font-sans text-foreground',
              step.status === 'failed' && 'text-destructive',
            )}
          >
            {step.script ? step.line : <PathText text={step.line} />}
          </li>
        ))}
      </ol>
    </details>
  );
}

export function StepRun({ run }: { run: ChatRun }) {
  const { settings } = use(ChatReading);
  const [open, setOpen] = useRowChoice(
    run.id,
    settings.steps || (settings.thinking && run.steps.some((step) => step.kind === 'thought')),
  );
  const rows = new Map<string, ChatStepLine[]>();
  for (const step of run.steps) {
    if (!open && !step.visible) continue;
    const key = step.editGroup ?? step.id;
    const row = rows.get(key);
    if (row) row.push(step);
    else rows.set(key, [step]);
  }
  return (
    <li className="group/row relative min-w-0 text-[13px] text-muted-foreground">
      <MessageTime at={run.at} side="left" />
      {!run.steps.some((step) => step.kind) ? (
        <Summary run={run} />
      ) : (
        <>
          {run.steps.some((step) => !step.visible) && (
            <Button
              variant="ghost"
              size="sm"
              className="max-w-full font-normal text-[13px]"
              aria-expanded={open}
              onClick={() => setOpen(!open)}
            >
              <ChevronRight
                aria-hidden
                className={cn(
                  'motion-safe:transition-transform motion-safe:duration-200',
                  open && 'rotate-90',
                )}
              />
              <span className="truncate">{run.text}</span>
            </Button>
          )}
          <ol className="grid min-w-0 gap-1">
            {[...rows].map(([id, steps]) => (
              <li key={id} data-step-id={id} className="min-w-0">
                {steps[0]?.kind === 'thought' ? (
                  <ThinkingBlock step={steps[0]} />
                ) : (
                  <ToolRow steps={steps} />
                )}
              </li>
            ))}
          </ol>
        </>
      )}
    </li>
  );
}
