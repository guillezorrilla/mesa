import { RefreshCw } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

/** Reads every agent's plan limits again, its icon turning while it does. */
export function RefreshLimitsButton(props: {
  label: string;
  refreshing: boolean;
  onRefresh: () => void;
}) {
  return (
    <Button
      size="sm"
      variant="ghost"
      className="h-7 text-xs"
      disabled={props.refreshing}
      onClick={props.onRefresh}
    >
      <RefreshCw aria-hidden className={cn('size-3.5', props.refreshing && 'animate-spin')} />
      {props.label}
    </Button>
  );
}
