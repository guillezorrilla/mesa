import type { ChatItem } from '@mesa/core';
import { Check, Circle, CircleDot, ListChecks } from 'lucide-react';
import { cn } from '@/lib/utils';

function latestPlan(messages: ChatItem[]) {
  for (let i = messages.length - 1; i >= 0; i--) {
    const item = messages[i];
    if (item?.from !== 'steps') continue;
    for (let j = item.steps.length - 1; j >= 0; j--) {
      const plan = item.steps[j]?.plan;
      if (plan) return plan;
    }
  }
}

export function PlanProgress({ messages }: { messages: ChatItem[] }) {
  const tasks = latestPlan(messages);
  if (!tasks?.length) return null;
  const done = tasks.filter((task) => task.status === 'completed').length;
  const current = tasks.find((task) => task.status === 'in_progress');
  return (
    <details className="group min-w-0 text-[13px]">
      <summary className="flex w-fit max-w-full cursor-pointer list-none items-center gap-2 rounded-full border bg-card px-3 py-1 hover:bg-muted [&::-webkit-details-marker]:hidden">
        <ListChecks aria-hidden className="size-4 shrink-0" />
        <span className="shrink-0 font-medium tabular-nums">
          {done} of {tasks.length} done
        </span>
        {current && <span className="truncate text-muted-foreground">{current.text}</span>}
      </summary>
      <ol className="mt-1 grid max-h-40 gap-1 overflow-y-auto rounded-lg border bg-card p-2">
        {tasks.map(({ status, text }, index) => {
          const Icon =
            status === 'completed' ? Check : status === 'in_progress' ? CircleDot : Circle;
          return (
            <li
              // biome-ignore lint/suspicious/noArrayIndexKey: the agent supplies an ordered checklist without ids.
              key={index}
              className={cn(
                'flex items-start gap-2 [overflow-wrap:anywhere]',
                status !== 'in_progress' && 'text-muted-foreground',
              )}
            >
              <Icon aria-hidden className="mt-0.5 size-4 shrink-0" />
              <span className="sr-only">{status.replace('_', ' ')}</span>
              {text}
            </li>
          );
        })}
      </ol>
    </details>
  );
}
