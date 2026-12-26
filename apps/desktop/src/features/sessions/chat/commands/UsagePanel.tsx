import type { PlanUsage } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { PlanLimitList } from '@/features/usage/limits/PlanLimitList';

/**
 * Claude Code's `/usage` as a panel (#1218): each limit a bar with its percent and when it resets,
 * and what contributes to it, collapsed, window by window. `/usage`'s card and the footer's usage
 * popover both show it.
 */
export function UsagePanel(props: { report: PlanUsage }) {
  const { notes, limits, contributors } = props.report;
  return (
    <div data-testid="usage-panel" className="flex flex-col gap-3 text-sm">
      {notes.map((note) => (
        <Muted key={note} size="xs">
          {note}
        </Muted>
      ))}
      <PlanLimitList limits={limits} />
      {contributors.windows.length > 0 && (
        <details className="group rounded-md border px-3 py-2">
          <summary className="cursor-pointer text-muted-foreground text-xs" data-card-control>
            {contributors.heading ?? 'What contributes to your usage'}
          </summary>
          <div className="mt-2 flex flex-col gap-3 text-xs">
            {contributors.notes.map((note) => (
              <Muted key={note} size="xs">
                {note}
              </Muted>
            ))}
            {contributors.windows.map((window, at) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: two windows may read alike.
              <div key={at} className="grid gap-1">
                <span className="font-medium">{window.title}</span>
                <ul className="grid gap-0.5">
                  {window.lines.map((line, at) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: two lines may read alike.
                    <li key={at} className="flex gap-3">
                      <span className="w-9 shrink-0 text-right text-muted-foreground tabular-nums">
                        {line.percent === undefined ? '' : `${line.percent}%`}
                      </span>
                      <span className="min-w-0 break-words">{line.text}</span>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        </details>
      )}
    </div>
  );
}
