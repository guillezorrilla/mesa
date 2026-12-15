import { limitTone } from '@mesa/core/browser';
import { Muted } from '@/components/Muted';
import { Progress } from '@/components/ui/progress';
import { toneIndicator } from '@/features/sessions/ContextBar';
import { cn } from '@/lib/utils';

/** One plan limit as a gauge shows it: its name, percent used, and when it resets in words. */
export type LimitGauge = { label: string; percent: number; resets?: string };

/** Whether a percent counts what is used or what is left (`appearance.statusBarPercent`). */
export type PercentShown = 'used' | 'remaining';

/** `38% used` or `62% left`. */
export const percentText = (percent: number, shown: PercentShown = 'used') =>
  shown === 'used' ? `${Math.round(percent)}% used` : `${Math.round(100 - percent)}% left`;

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
          <Progress
            value={shown === 'used' ? limit.percent : 100 - limit.percent}
            aria-label={`${limit.label}: ${percentText(limit.percent, shown)}`}
            className={cn('h-1.5', toneIndicator(limitTone(limit.percent)))}
          />
          {limit.resets && <Muted size="xs">Resets {limit.resets}</Muted>}
        </li>
      ))}
    </ul>
  );
}
