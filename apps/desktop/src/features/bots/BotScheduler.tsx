import { Muted } from '@/components/text/Muted';
import { SchedulerLine, SchedulerStep } from '@/features/automations/scheduler/SchedulerStep';
import type { Scheduler } from '@/features/automations/scheduler/useScheduler';
import { useBotsContext } from './useBots';

/**
 * The scheduler a bot needs, or the line that says the company turned bots off. Its Schedule says it
 * in `full`; the other screens in a line.
 */
export function BotScheduler(props: {
  scheduler: Scheduler;
  onInstalled: () => void;
  full?: boolean;
}) {
  const off = useBotsContext()?.off;
  if (off) return <Muted size="xs">{off}</Muted>;
  const Step = props.full ? SchedulerStep : SchedulerLine;
  return <Step scheduler={props.scheduler} onInstalled={props.onInstalled} />;
}
