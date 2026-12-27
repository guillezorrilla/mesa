import type { ChatStepLine } from '@mesa/core';
import { Check, ChevronRight, CircleAlert, FilePenLine } from 'lucide-react';
import { use } from 'react';
import { Stat } from '@/components/figures/Stat';
import { Notice } from '@/components/status/Notice';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { ChatReading, useRowChoice } from '../reading/reading';
import { ToolDetails } from './ToolDetails';

function Running({ step }: { step: ChatStepLine }) {
  const now = useNow();
  if (!step.startedAt || !step.elapsedAt || now < step.elapsedAt) return null;
  return (
    <span className="shrink-0 font-mono text-xs tabular-nums">
      {Math.floor((now - Date.parse(step.startedAt)) / 1000)}s
    </span>
  );
}

function Quiet({ at }: { at: number }) {
  return useNow() >= at ? (
    <Notice tone="warning" title="No output for two minutes" className="mt-1 w-fit px-2 py-1" />
  ) : null;
}

export function ToolRow({ steps }: { steps: ChatStepLine[] }) {
  const [open, setOpen] = useRowChoice(
    `tool:${steps[0]?.editGroup ?? steps[0]?.id}`,
    use(ChatReading).settings.steps,
  );
  const step = steps[0];
  if (!step) return null;
  const edit = step.kind === 'edit';
  const failed = step.status === 'failed';
  const running = step.status === 'running';
  const Icon = failed ? CircleAlert : running ? Spinner : edit ? FilePenLine : Check;
  const label = edit
    ? `${step.target}, ${steps.length} ${steps.length === 1 ? 'edit' : 'edits'}`
    : step.line;
  const sum = (key: 'added' | 'removed') => steps.reduce((n, s) => n + (s[key] ?? 0), 0);
  const inspectable = step.input !== undefined || step.output !== undefined || !!step.hunk?.length;
  const content = (
    <>
      <Icon aria-hidden className="size-3.5 shrink-0" />
      <span className="sr-only">{step.status} </span>
      <span className="truncate">{label}</span>
      {edit && <Stat added={sum('added')} removed={sum('removed')} />}
      {running && <Running step={step} />}
      {step.showElapsed && step.elapsedMs !== undefined && (
        <span>{Math.floor(step.elapsedMs / 1000)}s</span>
      )}
      {inspectable && (
        <ChevronRight
          aria-hidden
          className={cn(
            'motion-safe:transition-transform motion-safe:duration-200',
            open && 'rotate-90',
          )}
        />
      )}
    </>
  );
  return (
    <>
      {inspectable ? (
        <Button
          variant="ghost"
          size="sm"
          className={cn(
            'h-7 max-w-full justify-start rounded-full border bg-card font-normal text-[13px]',
            failed && 'text-destructive',
            open && 'bg-muted',
          )}
          title={step.target || step.line}
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {content}
        </Button>
      ) : (
        <span className="inline-flex max-w-full items-center gap-2 px-2 py-1">{content}</span>
      )}
      {running && step.quietAt && <Quiet at={step.quietAt} />}
      {open && (
        <div className="my-1 ml-4 grid min-w-0 gap-3 border-l pl-3">
          {steps.map((s) => (
            <ToolDetails key={s.id} step={s} />
          ))}
        </div>
      )}
    </>
  );
}
