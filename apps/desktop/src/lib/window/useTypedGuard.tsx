import { type FocusEvent, useRef, useState } from 'react';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';

type Field = HTMLInputElement | HTMLTextAreaElement;
const isText = (at: EventTarget): at is Field =>
  at instanceof HTMLTextAreaElement ||
  (at instanceof HTMLInputElement &&
    ['text', 'url', 'email', 'password', 'number'].includes(at.type));

/** Asks before what was typed in a dialog is dropped: spread `watch` on its box, close through `leave`, draw `ask`. */
export function useTypedGuard(more?: () => boolean, setup = false) {
  const first = useRef(new Map<Field, string>());
  const [going, setGoing] = useState<(() => void) | undefined>();
  const typed = () =>
    more?.() ||
    [...first.current].some(([field, value]) => field.isConnected && field.value !== value);
  return {
    watch: {
      onFocusCapture: (event: FocusEvent) => {
        const at = event.target;
        if (isText(at) && !first.current.has(at)) first.current.set(at, at.value);
      },
    },
    leave: (go: () => void) => {
      if (typed()) setGoing(() => go);
      else go();
    },
    /** Takes the question away, for a dialog that stays once it is answered. */
    stay: () => setGoing(undefined),
    ask: going && (
      <Dialog open onOpenChange={(open) => !open && setGoing(undefined)}>
        <DialogContent className="sm:max-w-md" data-testid="discard-typed" showCloseButton={false}>
          <DialogHeader>
            <DialogTitle>{setup ? 'Leave this setup?' : 'Discard what you typed?'}</DialogTitle>
            <DialogDescription>
              {setup
                ? 'What you filled in is not kept, and you start again next time.'
                : 'It is not saved anywhere yet.'}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setGoing(undefined)}>
              {setup ? 'Stay' : 'Keep editing'}
            </Button>
            <Button
              variant="destructive"
              onClick={() => {
                setGoing(undefined);
                going();
              }}
            >
              {setup ? 'Leave' : 'Discard'}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    ),
  };
}
