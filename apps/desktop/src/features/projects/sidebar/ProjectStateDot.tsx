import { stateTone } from '@/features/sessions/state/stateTone';
import { cn } from '@/lib/utils';
import type { ProjectUrgency } from './projectUrgency';

/** A project's most pressing state as a dot, which says it in words. */
export function ProjectStateDot(props: { urgency: ProjectUrgency; className?: string }) {
  const { state, line } = props.urgency;
  return (
    <span
      role="img"
      data-testid="project-state"
      data-state={state}
      aria-label={line}
      title={line}
      className={cn('size-1.5 shrink-0 rounded-full', stateTone(state).fill, props.className)}
    />
  );
}
