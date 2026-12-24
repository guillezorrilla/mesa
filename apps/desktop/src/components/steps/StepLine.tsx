import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import { StepMark, type StepState } from './StepMark';

/** One thing of a StepSection, in a `ul`: how it stands, what it is for, and what does it. */
export function StepLine(props: {
  state: StepState;
  title: string;
  line?: ReactNode;
  action?: ReactNode;
  children?: ReactNode;
}) {
  const { state } = props;
  return (
    <li className="flex gap-3">
      <StepMark state={state} />
      <div className="min-w-0 flex-1 space-y-2">
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0">
            <p className="text-sm">
              {props.title}
              {state === 'done' && <span className="sr-only">, done</span>}
            </p>
            {props.line && <Muted size="xs">{props.line}</Muted>}
          </div>
          {props.action && <div className="flex shrink-0 items-center gap-1">{props.action}</div>}
        </div>
        {props.children}
      </div>
    </li>
  );
}
