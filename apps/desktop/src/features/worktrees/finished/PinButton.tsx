import { Pin } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

/** Pins a finished worktree, so no cleanup removes it; with `pinned`, a toggle that shows it. */
export function PinButton(props: { branch: string; pinned?: boolean; onClick: () => void }) {
  const { pinned } = props;
  return (
    <Button
      type="button"
      variant={pinned ? 'secondary' : 'outline'}
      size="xs"
      className={cn(pinned !== undefined && 'w-26')}
      aria-pressed={pinned}
      aria-label={`Pin and keep ${props.branch}`}
      onClick={props.onClick}
    >
      <Pin aria-hidden className={cn(pinned && 'fill-current')} />
      {pinned ? 'Pinned' : 'Pin and keep'}
    </Button>
  );
}
