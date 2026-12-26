import type { ProjectMove } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { MoveList } from './MoveList';
import { projectWords } from './moveWords';
import { ProfileName } from './ProfileName';

/** Moves made earlier whose original is still here. */
export function OpenMoves(props: {
  moves: readonly ProjectMove[];
  onOpen: (move: ProjectMove) => void;
}) {
  if (props.moves.length === 0) return null;
  return (
    <ul aria-label="Copied earlier" className="divide-y rounded-lg bg-muted/50">
      {props.moves.map((move) => {
        const copied = move.state === 'copied';
        const names = projectWords(move.projects);
        const { left } = move;
        const next = left
          ? left.how === 'undo'
            ? 'Undo the rest...'
            : 'Remove the rest...'
          : copied
            ? 'Keep or remove...'
            : 'Continue';
        return (
          <li key={move.id} className="grid gap-1 px-3 py-2 text-xs leading-5">
            <div className="flex items-center gap-3">
              <p className="min-w-0 flex-1 break-words">
                {left?.how === 'undo' ? (
                  <>
                    You undid the copy of {names}. Part of it is still in{' '}
                    <ProfileName name={move.to} />.
                  </>
                ) : left ? (
                  <>
                    You moved {names} to <ProfileName name={move.to} />. Part of the originals is
                    still here.
                  </>
                ) : (
                  <>
                    {copied ? 'You copied' : 'The copy was cut off:'} {names} to{' '}
                    <ProfileName name={move.to} />
                    {copied && '. The originals are still here.'}
                  </>
                )}
              </p>
              <Button
                type="button"
                size="sm"
                variant="outline"
                data-testid="move-open"
                aria-label={`${next} ${names} to ${move.to}`}
                onClick={() => props.onOpen(move)}
              >
                {next}
              </Button>
            </div>
            {left && <MoveList name="What is left, and why" open items={left.stays} />}
          </li>
        );
      })}
    </ul>
  );
}
