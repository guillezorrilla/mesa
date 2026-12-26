import type { ComponentProps } from 'react';
import { Muted } from '@/components/text/Muted';
import { SchedulerStep } from '@/features/automations/scheduler/SchedulerStep';
import { useBotsContext } from './useBots';

/** The scheduler a bot needs, or the line that says the company turned bots off. */
export function BotScheduler(props: ComponentProps<typeof SchedulerStep>) {
  const off = useBotsContext()?.off;
  return off ? <Muted size="xs">{off}</Muted> : <SchedulerStep {...props} />;
}
