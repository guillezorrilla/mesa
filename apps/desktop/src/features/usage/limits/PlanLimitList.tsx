import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';
import { LimitBar } from './LimitBar';
import type { LimitGauge } from './limitText';
import { type PercentShown, percentText } from './percentShown';

/**
 * Plan limits as gauges (#1218, #1315): each a bar toned as the context bar is, its percent and
 * when it resets. The chat's `/usage` card, Usage's Plan limits and the status bar's details show it.
 */
export function PlanLimitList(props: {
  limits: readonly LimitGauge[];
  shown?: PercentShown;
  className?: string;
}) {
  const shown = props.shown ?? 'used';
  return (
    <ul className={cn('flex flex-col gap-3', props.className)}>
      {props.limits.map((limit) => (
        <li key={limit.label} className="grid gap-1">
          <div className="flex items-baseline justify-between gap-3">
            <span className="font-medium">{limit.label}</span>
            <span className="text-muted-foreground tabular-nums">
              {percentText(limit.percent, shown)}
            </span>
          </div>
          <LimitBar
            percent={limit.percent}
            shown={shown}
            aria-label={`${limit.label}: ${percentText(limit.percent, shown)}`}
            className="h-1.5"
          />
          {limit.resets && <Muted size="xs">Resets {limit.resets}</Muted>}
        </li>
      ))}
    </ul>
  );
}
