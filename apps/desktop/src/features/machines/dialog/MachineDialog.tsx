import type { CloudId } from '@mesa/core';
import { Dialog, DialogContent } from '@/components/ui/dialog';
import { aboutMac, PlaceContext, usePlace } from '@/lib/place/usePlace';
import { CloudPage } from '../cloud/CloudPage';
import { CodePage } from '../code/CodePage';
import { ConnectPage } from '../connect/ConnectPage';
import { StartPage } from '../connect/StartPage';
import { UndoPage } from '../move/undo/UndoPage';
import { WorkPage } from '../move/WorkPage';

/** What the window shows: how to add one, connecting it, the work that goes to it, or taking that back. */
export type MachineView =
  | { view: 'start' }
  | { view: 'cloud'; cloud: CloudId; name?: string }
  | { view: 'connect'; to: string }
  | { view: 'code'; name: string; also?: string | undefined }
  | { view: 'work' | 'undo'; name: string };

export type PageProps = { onView: (view: MachineView) => void };

/** Add machine, and what goes to one. It is about this Mac, whatever the window shows. */
export function MachineDialog(props: PageProps & { view: MachineView; onClose: () => void }) {
  const place = usePlace();
  const { view, onView, onClose } = props;
  const opens = (name: string) =>
    place.machine === name
      ? undefined
      : () => {
          onClose();
          place.show(name);
        };
  return (
    <PlaceContext value={aboutMac(place)}>
      <Dialog open onOpenChange={(open) => !open && onClose()}>
        <DialogContent
          data-testid="machine-dialog"
          // The window itself, not what scrolls in it, whose outline would frame the whole page.
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            if (event.currentTarget instanceof HTMLElement) event.currentTarget.focus();
          }}
          className="flex max-h-[85vh] flex-col gap-0 overflow-hidden bg-card p-0 sm:max-w-2xl"
        >
          {view.view === 'start' && <StartPage onView={onView} />}
          {view.view === 'cloud' && (
            <CloudPage cloud={view.cloud} name={view.name} onView={onView} />
          )}
          {view.view === 'connect' && (
            <ConnectPage
              to={view.to}
              onBack={() => onView({ view: 'start' })}
              onDone={(name) => onView({ view: 'work', name })}
              onClose={onClose}
            />
          )}
          {view.view === 'work' && (
            <WorkPage
              name={view.name}
              onOpen={opens(view.name)}
              onView={onView}
              onClose={onClose}
            />
          )}
          {view.view === 'code' && (
            <CodePage name={view.name} also={view.also} next="Done" onNext={onClose} />
          )}
          {view.view === 'undo' && <UndoPage name={view.name} onClose={onClose} />}
        </DialogContent>
      </Dialog>
    </PlaceContext>
  );
}
