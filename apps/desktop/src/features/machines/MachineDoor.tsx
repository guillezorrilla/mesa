import { Server } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { MachineState } from './MachineState';

/** The window until a machine answers for the first time: nothing of it was read yet. */
export function MachineDoor() {
  const { machine, status, connect, show } = usePlace();
  if (!machine || !status) return null;
  const away = status.state === 'away';
  const first = status.state === 'connecting';
  return (
    <main
      data-testid="machine-door"
      data-tauri-drag-region="deep"
      className="flex h-screen select-none flex-col items-center justify-center bg-background px-6"
    >
      <div className="w-full max-w-sm space-y-5">
        <div className="space-y-2">
          <div className="flex items-center justify-between gap-3">
            <h1 className="flex min-w-0 items-center gap-2.5 text-xl font-semibold tracking-tight">
              <Server aria-hidden className="size-5 shrink-0 text-muted-foreground" />
              <span className="truncate">{machine}</span>
            </h1>
            <span role="status">
              <MachineState status={status} />
            </span>
          </div>
          <Muted>
            {first
              ? 'Its sessions show here once it answers.'
              : 'It does not answer, and Mesa keeps trying. To see why, go back and choose Test in Settings, Machines.'}
          </Muted>
        </div>
        <div className="flex gap-2">
          {!first && (
            <Button disabled={!away} onClick={connect}>
              {away ? 'Connect' : 'Connecting'}
            </Button>
          )}
          <Button variant="outline" onClick={() => show()}>
            Back to your Mac
          </Button>
        </div>
      </div>
    </main>
  );
}
