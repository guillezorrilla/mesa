import { cn } from '@/lib/utils';

/** Added and removed line counts, as +12 -3; nothing when neither is known, which is not +0 -0. */
export function Stat(props: { added: number | null; removed: number | null; className?: string }) {
  if (props.added === null && props.removed === null) return null;
  return (
    <span className={cn('shrink-0 font-mono text-xs tabular-nums', props.className)}>
      <span className="text-state-idle">+{(props.added ?? 0).toLocaleString('en-US')}</span>{' '}
      <span className="text-state-failed">-{(props.removed ?? 0).toLocaleString('en-US')}</span>
    </span>
  );
}
