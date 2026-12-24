import type { ReactNode } from 'react';
import { PlaceText } from '@/lib/place/PlaceText';
import { StepMark } from './StepMark';

/**
 * One step of a numbered guide: its number in a small circle, an optional title and one line, then
 * what the step holds (a field, a path to copy, a button). A `done` one has a check for its number.
 */
export function NumberedStep(props: {
  n: number;
  title?: string;
  line?: string;
  done?: boolean;
  /** At the end of the title's line. */
  action?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <li className="flex gap-3">
      <StepMark state={props.done ? 'done' : 'todo'} n={props.n} />
      <div className="grid min-w-0 flex-1 gap-2">
        {props.title && (
          <div className="grid gap-0.5">
            <div className="flex items-center justify-between gap-2">
              <p className="text-sm font-medium">
                <PlaceText>{props.title}</PlaceText>
                {props.done && <span className="sr-only">, done</span>}
              </p>
              {props.action}
            </div>
            {props.line && <p className="text-sm text-muted-foreground">{props.line}</p>}
          </div>
        )}
        {props.children}
      </div>
    </li>
  );
}
