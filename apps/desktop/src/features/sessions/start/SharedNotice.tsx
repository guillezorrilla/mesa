import { Clock, type LucideIcon, TriangleAlert, Unlink } from 'lucide-react';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import type { CommandError } from '@/lib/useCommand';
import { reasonOf } from '../share/shareWords';

/** Why a share link opened nothing, in words, and the one thing to do about it. */
export function SharedNotice(props: {
  /** The refusal; none when the link itself is not whole. */
  error?: CommandError;
  onPaste: () => void;
  onAgain: () => void;
  onClose: () => void;
}) {
  const reason = reasonOf(props.error);
  const [Icon, title, text, next]: [LucideIcon, string, string, [string, () => void]?] =
    reason === 'unknown_share'
      ? [
          Clock,
          'This share is gone',
          'It expired, or the person who shared it took it back. Ask them for a new link.',
        ]
      : !props.error || reason === 'wrong_key'
        ? [
            Unlink,
            'This link does not open',
            'Part of it is missing or was changed. Copy the whole link from where you got it, then paste it here.',
            ['Paste the link', props.onPaste],
          ]
        : [
            TriangleAlert,
            'This share did not open',
            props.error.message,
            ['Try again', props.onAgain],
          ];
  return (
    <Dialog open onOpenChange={(open) => !open && props.onClose()}>
      <DialogContent data-testid="shared-notice" className="grid-cols-[auto_1fr] gap-x-3">
        <Icon aria-hidden className="mt-px size-4 text-muted-foreground" />
        <DialogHeader className="pr-4">
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription className="break-words">{text}</DialogDescription>
        </DialogHeader>
        <DialogFooter className="col-span-2">
          <Button type="button" variant="outline" onClick={props.onClose}>
            Close
          </Button>
          {next && (
            <Button type="button" onClick={next[1]}>
              {next[0]}
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
