import type { MachineMove } from '@mesa/core';
import { formatBytes } from '@mesa/core/browser';
import { Check, Loader2 } from 'lucide-react';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { MachineMoveChoice } from '@/lib/client/mesa/machineMoves';
import { MachinePage } from '../dialog/MachinePage';
import { MoveBar } from './MoveBar';
import { parts } from './moveText';

/** The copy on its way, part by part; it goes on when this is closed. */
export function CopyStep(props: {
  name: string;
  choice: MachineMoveChoice | undefined;
  move: MachineMove | undefined;
  onClose: () => void;
}) {
  const progress = props.move?.progress;
  const all = props.choice ? parts(props.choice) : [];
  const now = progress ? all.findIndex(({ at }) => at === progress.at) : -1;
  return (
    <MachinePage
      title={`Copying to ${props.name}`}
      line="This Mac is not changed. You can close this window, and the copy goes on."
      foot={
        <div className="flex items-center justify-end gap-2">
          <div className="mr-auto">
            {progress ? (
              <Muted size="xs" role="status" className="tabular-nums">
                {formatBytes(progress.done)} of {formatBytes(progress.all)}
              </Muted>
            ) : (
              <Working>Looking at what goes to {props.name}</Working>
            )}
          </div>
          <Button variant="outline" onClick={props.onClose}>
            Close
          </Button>
        </div>
      }
    >
      <MoveBar at={3} />
      <ul className="space-y-3">
        {all.map(({ at, title }, index) => (
          <li key={at} className="flex items-center gap-3 text-sm">
            {index < now ? (
              <Check aria-hidden className="size-4 shrink-0 text-state-idle" />
            ) : index === now ? (
              <Loader2
                aria-hidden
                className="size-4 shrink-0 animate-spin text-muted-foreground motion-reduce:animate-none"
              />
            ) : (
              <span aria-hidden className="mx-1 size-2 shrink-0 rounded-full border" />
            )}
            <span className={index > now ? 'text-muted-foreground' : undefined}>{title}</span>
            <span className="sr-only">
              {index < now ? 'copied' : index === now ? 'copying' : 'waits'}
            </span>
          </li>
        ))}
      </ul>
    </MachinePage>
  );
}
