import { Dialog, DialogContent } from '@/components/ui/dialog';
import { PlaceContext, THIS_MAC, usePlace } from '@/lib/place/usePlace';
import { GuidePage } from '../guide/GuidePage';
import { MovePage } from '../move/MovePage';
import { SetupPage } from '../setup/SetupPage';
import { PickPage } from './PickPage';
import { StartPage } from './StartPage';

/** What the window shows: how to add one, the two ways, or the setup of one that is added, or the move to it. */
export type MachineView =
  | { view: 'start' | 'pick' | 'guide' }
  | { view: 'setup' | 'move'; name: string };

export type PageProps = { onView: (view: MachineView) => void };

/** Add machine, its guide, and a machine's setup. It is about this Mac, whatever the window shows. */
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
    <PlaceContext
      value={{
        ...THIS_MAC,
        mac: place.mac,
        known: place.known,
        refreshKnown: place.refreshKnown,
        changed: place.changed,
      }}
    >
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
          {view.view === 'pick' && <PickPage onView={onView} />}
          {view.view === 'guide' && <GuidePage onView={onView} />}
          {view.view === 'setup' && (
            <SetupPage
              name={view.name}
              onClose={onClose}
              onOpen={opens(view.name)}
              onMove={() => onView({ view: 'move', name: view.name })}
            />
          )}
          {view.view === 'move' && (
            <MovePage
              name={view.name}
              onOpen={opens(view.name)}
              onSetup={() => onView({ view: 'setup', name: view.name })}
              onClose={onClose}
            />
          )}
        </DialogContent>
      </Dialog>
    </PlaceContext>
  );
}
