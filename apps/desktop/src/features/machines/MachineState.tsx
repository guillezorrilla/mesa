import type { MachineStatus } from '@/lib/bridge/platform';
import { cn } from '@/lib/utils';
import { STATES } from './machineWords';

/** How the connection to a machine is: a dot and its word. */
export function MachineState({ status }: { status: MachineStatus }) {
  const { label, dot } = STATES[status.state];
  return (
    <span className="inline-flex items-center gap-1.5 whitespace-nowrap text-xs">
      <span aria-hidden className={cn('size-2 shrink-0 rounded-full', dot)} />
      {label}
    </span>
  );
}
