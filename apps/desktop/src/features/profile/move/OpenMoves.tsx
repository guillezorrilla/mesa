import type { ProjectMove } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { ProfileName } from './ProfileName';

/** Moves made earlier whose original is still here. */
export function OpenMoves(props: {
  moves: readonly ProjectMove[];
  onOpen: (move: ProjectMove) => void;
}) {
  if (props.moves.length === 0) return null;
  return (
    <ul aria-label="Copied earlier" className="divide-y rounded-md border bg-card">
      {props.moves.map((move) => (
        <li key={move.id} className="flex items-center gap-3 px-3 py-2 text-xs leading-5">
          <p className="min-w-0 flex-1 break-words">
            {move.projects.join(', ')} {move.state === 'copied' ? 'copied to' : 'half copied to'}{' '}
            <ProfileName name={move.to} />
          </p>
          <Button
            type="button"
            size="sm"
            variant="outline"
            data-testid="move-open"
            aria-label={`${move.state === 'copied' ? 'Decide' : 'Go on'}: ${move.projects.join(', ')} to ${move.to}`}
            onClick={() => props.onOpen(move)}
          >
            {move.state === 'copied' ? 'Decide' : 'Go on'}
          </Button>
        </li>
      ))}
    </ul>
  );
}
