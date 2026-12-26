import { cn } from '@/lib/utils';

/**
 * A row of tiny bars, one per count, scaled to the largest: how a count moved over a range. With a
 * `target` the bars are readings, not failures: blue, the last one strongest, under its line.
 */
export function Sparkline(props: {
  counts: readonly number[];
  target?: number;
  className?: string;
  label?: string;
}) {
  const { counts, target } = props;
  const top = Math.max(target === undefined ? 1 : 0, ...counts, target ?? 0) || 1;
  const bar = (count: number, at: number) => {
    if (!count) return 'bg-border';
    if (target === undefined) return 'bg-state-failed/70';
    return at === counts.length - 1 ? 'bg-state-working' : 'bg-state-working/40';
  };
  return (
    <span
      role="img"
      aria-label={props.label ?? `counts ${counts.join(', ')}`}
      className={cn('relative inline-flex h-4 shrink-0 items-end gap-px', props.className)}
    >
      {counts.map((count, i) => (
        <span
          // biome-ignore lint/suspicious/noArrayIndexKey: one bar per bucket, in order
          key={i}
          className={cn(
            'rounded-[1px]',
            target === undefined ? 'w-[3px]' : 'flex-1',
            bar(count, i),
          )}
          style={{ height: `${count ? Math.max(15, (count / top) * 100) : 12}%` }}
        />
      ))}
      {target !== undefined && (
        <span
          data-testid="target-line"
          className="absolute inset-x-0 border-muted-foreground border-t border-dashed"
          style={{ bottom: `${(target / top) * 100}%` }}
        />
      )}
    </span>
  );
}
