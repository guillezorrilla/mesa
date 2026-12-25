import type { CloudPart } from '@mesa/core';
import { ErrorLine } from '@/components/status/ErrorLine';
import { StepLine } from '@/components/steps/StepLine';
import type { StepState } from '@/components/steps/StepMark';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { DialogClose } from '@/components/ui/dialog';
import { Trust } from '../connect/Trust';
import { MachinePage } from '../dialog/MachinePage';
import { OutLink } from '../OutLink';
import { type Making, PARTS } from './useCloud';

/** Step 3: each part as it goes. It stops where the cloud refuses, or where only the person can say yes. */
export function CreatingPage({ name, making }: { name: string; making: Making }) {
  const { stand, error, busy, stopping, undeleted } = making;
  const at = PARTS.indexOf(making.part);
  const lines: Record<CloudPart, readonly [title: string, line: string]> = {
    network: ['Close the network', `Only ${making.cloud.only} may reach it.`],
    create: [`Create ${name}`, 'With a disk of its own.'],
    connect: ['Connect this Mac to it', 'With a key made only for this machine.'],
    install: ['Install Mesa on it', 'With tmux and git.'],
  };
  const stateOf = (index: number): StepState => {
    if (index !== at) return index < at ? 'done' : 'todo';
    if (busy) return 'now';
    return stand?.needs && !error ? 'asks' : 'failed';
  };
  const failed = error ?? stand;
  return (
    <MachinePage
      title={`Creating ${name}`}
      line="Step 3 of 3"
      foot={
        <>
          <Muted size="xs">
            {stopping
              ? 'It ends what it is doing, then deletes what was made.'
              : `${busy ? 'It goes on when you close this. Settings, Machines shows it.' : 'You can close this and go on later in Settings, Machines.'}${at > 0 && stand?.machine !== 'none' ? ' It costs money until you delete it.' : ''}`}
          </Muted>
          <div className="flex items-center justify-end gap-2">
            <Button variant="outline" disabled={stopping} onClick={making.stop}>
              {stopping ? 'Stopping' : at > 0 ? 'Stop and delete it' : 'Stop'}
            </Button>
            <DialogClose asChild>
              {/* What it asks or could not do has the main button. */}
              <Button variant={busy ? 'default' : 'outline'}>Close</Button>
            </DialogClose>
          </div>
        </>
      }
    >
      <ul className="space-y-4" aria-live="polite">
        {PARTS.map((part, index) => {
          const [title, line] = lines[part];
          const state = stateOf(index);
          const doing = `${making.now ? `${making.now}.` : line} This can take some minutes.`;
          return (
            <StepLine
              key={part}
              state={state}
              title={title}
              line={state === 'now' ? doing : state !== 'todo' && line}
            >
              {state === 'asks' && stand?.needs === 'yes' && (
                <Trust stand={stand} onYes={(trust) => making.goOn({ trust })} />
              )}
              {state === 'asks' && stand?.needs === 'open' && (
                <>
                  <p className="wrap-anywhere text-sm">{stand.message}</p>
                  <Button size="sm" onClick={() => making.goOn({ open: true })}>
                    Go on anyway
                  </Button>
                </>
              )}
              {state === 'failed' && failed && (
                <>
                  <ErrorLine className="wrap-anywhere">{failed.message}</ErrorLine>
                  <div className="flex flex-wrap gap-2">
                    {failed.why === 'signed-out' ? (
                      <Button size="sm" onClick={making.signIn}>
                        Sign in to {making.cloud.short}
                      </Button>
                    ) : (
                      <Button size="sm" onClick={() => (undeleted ? making.stop() : making.goOn())}>
                        {undeleted ? 'Look again' : 'Try again'}
                      </Button>
                    )}
                    {!undeleted && stand?.machine === 'none' && (
                      <Button size="sm" variant="outline" onClick={making.chooseAgain}>
                        Choose again
                      </Button>
                    )}
                    {failed.link && <OutLink link={failed.link} />}
                  </div>
                </>
              )}
            </StepLine>
          );
        })}
      </ul>
    </MachinePage>
  );
}
