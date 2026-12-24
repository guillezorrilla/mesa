import { Dialog, DialogContent } from '@/components/ui/dialog';
import { aboutMac, PlaceContext, usePlace } from '@/lib/place/usePlace';
import { CodePage } from '../code/CodePage';
import { ConnectPage } from '../connect/ConnectPage';
import { StartPage } from '../connect/StartPage';
import { GooglePage } from '../google/GooglePage';
import type { CloudId } from '../guide/clouds';
import { keepDraft, keptDraft } from '../guide/draft';
import { GuidePage } from '../guide/GuidePage';
import { UndoPage } from '../move/undo/UndoPage';
import { WorkPage } from '../move/WorkPage';

/** What the window shows: how to add one, connecting it, the work that goes to it, or taking that back. */
export type MachineView =
  | { view: 'start' }
  | { view: 'google'; name?: string }
  | { view: 'guide'; cloud: CloudId }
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
          {view.view === 'google' && <GooglePage name={view.name} onView={onView} />}
          {view.view === 'guide' && <GuidePage cloud={view.cloud} onView={onView} />}
          {view.view === 'connect' && (
            <ConnectPage
              to={view.to}
              onBack={() => onView({ view: 'start' })}
              onDone={(name) => {
                // The guide made this one: its place in it is not needed any more.
                if (keptDraft()?.values.name === view.to) keepDraft(undefined);
                onView({ view: 'work', name });
              }}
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
