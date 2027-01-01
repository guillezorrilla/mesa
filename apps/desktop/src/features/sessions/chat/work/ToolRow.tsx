import type { ChatStepLine } from '@mesa/core';
import { Check, ChevronRight, CircleAlert, FilePenLine, PanelRightOpen } from 'lucide-react';
import { use } from 'react';
import { Stat } from '@/components/figures/Stat';
import { Notice } from '@/components/status/Notice';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { isImage } from '@/features/git/diff/images/imageSides';
import { nameOf } from '@/lib/text/path';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { SessionFilesContext } from '../../pane/files/sessionFiles';
import { ChatImage } from '../messages/ChatImage';
import { FileLink } from '../messages/FileLink';
import { ChatReading, useRowChoice } from '../reading/reading';
import { ToolDetails } from './ToolDetails';

function Running({ step }: { step: ChatStepLine }) {
  const now = useNow(1000);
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
  const files = use(SessionFilesContext);
  const step = steps[0];
  if (!step) return null;
  const edit = step.kind === 'edit';
  const failed = step.status === 'failed';
  const running = step.status === 'running';
  const Icon = failed ? CircleAlert : running ? Spinner : edit ? FilePenLine : Check;
  // The file it read or changed, which opens beside the chat; its chip names it then.
  const file =
    files && (step.kind === 'read' || edit) && step.status === 'done'
      ? (step.file ?? step.target)
      : undefined;
  const edits = `${steps.length} ${steps.length === 1 ? 'edit' : 'edits'}`;
  const label = edit
    ? file
      ? edits
      : `${step.target}, ${edits}`
    : file
      ? 'Read'
      : (step.purpose ?? (step.kind === 'command' && step.target ? step.target : step.line));
  const sum = (key: 'added' | 'removed') => steps.reduce((n, s) => n + (s[key] ?? 0), 0);
  const inspectable = step.input !== undefined || step.output !== undefined || !!step.hunk?.length;
  const content = (
    <>
      <Icon aria-hidden className={cn('size-3.5 shrink-0', failed && 'text-destructive')} />
      <span className="sr-only">{step.status} </span>
      <span className={cn('truncate', label === step.target && !edit && 'font-mono text-xs')}>
        {label}
      </span>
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
      <div className="flex min-w-0 items-center gap-2">
        {inspectable ? (
          <Button
            variant="ghost"
            size="sm"
            className={cn(
              'h-7 max-w-full justify-start rounded-full border bg-card font-normal text-[13px]',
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
        {file && (
          <span className="inline-flex max-w-60 shrink-0 items-center gap-1 rounded bg-muted px-1.5 py-0.5 align-middle font-mono text-xs">
            <PanelRightOpen aria-hidden className="size-3 shrink-0" />
            <FileLink target={file}>{nameOf(file)}</FileLink>
          </span>
        )}
      </div>
      {running && step.quietAt && <Quiet at={step.quietAt} />}
      {step.kind === 'read' && step.status === 'done' && step.target && isImage(step.target) && (
        <div className="mt-1 ml-4 w-fit max-w-full [&_img]:max-h-40 [&_img]:w-auto">
          <ChatImage target={step.file ?? step.target} alt={step.target}>
            {null}
          </ChatImage>
        </div>
      )}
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
