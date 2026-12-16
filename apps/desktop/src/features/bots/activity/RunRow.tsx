import { Clock, HeartPulse, Zap } from 'lucide-react';
import type { RunHeader } from './entryWords';

/** Where a rule's run starts in its bot's chat: from where, which rule, what happened and when. */
export function RunRow({ run, prompt }: { run: RunHeader; prompt?: string }) {
  const Icon = run.preset ? HeartPulse : run.source === 'Scheduled' ? Clock : Zap;
  const line = (
    <>
      <Icon aria-hidden className="size-4 shrink-0" />
      <span>{run.source}</span>
      <span className="font-medium text-foreground">{run.rule}</span>
      {run.event && <span className="min-w-0 truncate">{run.event}</span>}
      <time dateTime={run.at} className="ml-auto shrink-0 tabular-nums">
        {new Date(run.at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}
      </time>
    </>
  );
  const row = 'flex min-w-0 items-center gap-2';
  return (
    <li
      data-testid="chat-run"
      className="border-t pt-5 text-[13px] text-muted-foreground first:border-t-0 first:pt-0"
    >
      {prompt ? (
        <details>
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
