import { type ReactNode, Suspense } from 'react';
import { BusyScreen } from '@/components/BusyScreen';
import { useMacRead } from '../mac/useMacRead';
import { TicketsBody } from './TicketsBody';

/**
 * The Work tab's tickets: a project's followed tickets (Mesa's ticket views), one project at a
 * time, under `header`.
 */
export type TicketProps = { header?: ReactNode; query: string; onProjectChange: () => void };
export function TicketsScreen(props: TicketProps) {
  const { answer } = useMacRead({ method: 'projects' });
  return (
    <Suspense fallback={<BusyScreen label="Asking for your projects..." header={props.header} />}>
      <TicketsBody projects={answer} {...props} />
    </Suspense>
  );
}
