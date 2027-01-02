import { clock } from '@mesa/core/browser';
import { Clock, HeartPulse, Zap } from 'lucide-react';
import { useRowChoice } from '@/features/sessions/chat/reading/reading';
import type { RunHeader } from './entryWords';

/** Where a rule's run starts in its bot's chat: from where, which rule, what happened and when. */
export function RunRow({ run, prompt }: { run: RunHeader; prompt?: string }) {
  const [open, setOpen] = useRowChoice(run.id, false);
  const Icon = run.preset ? HeartPulse : ['Scheduled', 'Wait'].includes(run.source) ? Clock : Zap;
  const line = (
    <>
      <Icon aria-hidden className="size-4 shrink-0" />
      <span className="min-w-0 truncate">
        {run.source} · <span className="text-foreground">{run.rule}</span>
        {run.event && ` · ${run.event}`} ·{' '}
        <time dateTime={run.at} className="tabular-nums">
          {clock(run.at)}
        </time>
      </span>
    </>
  );
  const row = 'flex min-w-0 items-center gap-2';
  return (
    <li data-testid="chat-run" className="pt-2 text-[15px] text-muted-foreground first:pt-0">
      {prompt ? (
        <details open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
          <summary
            title="Show what it was asked"
            className={`${row} cursor-pointer list-none rounded-md hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring [&::-webkit-details-marker]:hidden`}
          >
            {line}
          </summary>
          <p className="mt-2 whitespace-pre-wrap break-words pl-6">{prompt}</p>
        </details>
      ) : (
        <div className={row}>{line}</div>
      )}
    </li>
  );
}
