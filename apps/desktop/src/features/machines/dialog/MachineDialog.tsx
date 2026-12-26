import type { CloudId } from '@mesa/core';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { DIALOG_WIDTH, Dialog, DialogContent } from '@/components/ui/dialog';
import { aboutMac, PlaceContext, usePlace } from '@/lib/place/usePlace';
import { cn } from '@/lib/utils';
import { CloudPage } from '../cloud/CloudPage';
import { ConnectPage } from '../connect/ConnectPage';
import { StartPage } from '../connect/StartPage';
import { CodeThenWork } from '../move/CodeThenWork';
import { UndoPage } from '../move/undo/UndoPage';
import { WorkPage } from '../move/WorkPage';
import { useGuard } from './useGuard';
import { HoldContext } from './useHold';

/** What the window shows: how to add one, connecting it, the work that goes to it, or taking that back. */
export type MachineView =
  | { view: 'start' }
  | { view: 'cloud'; cloud: CloudId; name?: string }
  | { view: 'connect'; to: string }
  | { view: 'code'; name: string; also?: string | undefined }
  /** `coded`: its code was connected just now. */
  | { view: 'work'; name: string; coded?: boolean }
  | { view: 'undo'; name: string };

export type PageProps = { onView: (view: MachineView) => void };

/** Add machine, and what goes to one. It is about this Mac, whatever the window shows. */
export function MachineDialog(props: PageProps & { view: MachineView; onClose: () => void }) {
  const place = usePlace();
  const { view, onView } = props;
  const guard = useGuard(props.onClose);
  const onClose = guard.close;
  const opens = (name: string) =>
    place.machine === name
      ? undefined
      : () => {
          props.onClose();
          place.show(name);
        };
  return (
    <PlaceContext value={aboutMac(place)}>
      <Dialog open onOpenChange={(open) => !open && onClose()}>
        <DialogContent
          data-testid="machine-dialog"
          setup
          onInput={guard.onInput}
          // The window itself, not what scrolls in it, whose outline would frame the whole page.
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            if (event.currentTarget instanceof HTMLElement) event.currentTarget.focus();
          }}
          className={cn(
            'flex max-h-[calc(100dvh-2rem)] flex-col gap-0 overflow-hidden p-0',
            DIALOG_WIDTH.medium,
          )}
        >
          <HoldContext value={guard}>
            {view.view === 'start' && <StartPage onView={onView} />}
            {view.view === 'cloud' && (
              <CloudPage cloud={view.cloud} name={view.name} onView={onView} />
            )}
            {view.view === 'connect' && (
              <ConnectPage
                to={view.to}
                onBack={() => onView({ view: 'start' })}
                onDone={(name) => onView({ view: 'work', name })}
              />
            )}
            {view.view === 'work' && (
              <WorkPage
                name={view.name}
                coded={view.coded}
                onOpen={opens(view.name)}
                onView={onView}
                onClose={onClose}
              />
            )}
            {view.view === 'code' && (
              <CodeThenWork name={view.name} also={view.also} onView={onView} onClose={onClose} />
            )}
            {view.view === 'undo' && <UndoPage name={view.name} onClose={onClose} />}
          </HoldContext>
        </DialogContent>
      </Dialog>
      {guard.asking && (
        <ActionDialog
          testId="machine-stop"
          title="Stop here?"
          description="What runs now ends, and what you typed is not kept. What is finished stays."
          cancel="Keep going"
          submit={{ label: 'Stop', testId: 'machine-stop-yes', disabled: false }}
          onSubmit={guard.stop}
          onCancel={guard.keep}
        />
      )}
    </PlaceContext>
  );
}
