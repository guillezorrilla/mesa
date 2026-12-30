import { cn } from '@/lib/utils';

/** The bots' mark for something not looked at yet: a plain dot, where a session card turns green. */
export function UnreadDot({ label, className }: { label: string; className?: string }) {
  return (
    <span
      role="img"
      aria-label={label}
      data-testid="bot-unread"
      className={cn('size-1.5 shrink-0 rounded-full bg-foreground', className)}
    />
  );
}
