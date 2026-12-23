import { Clock, Lock, type LucideIcon, TriangleAlert, Unlink } from 'lucide-react';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import type { CommandError } from '@/lib/calls/useCommand';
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
      : reason === 'company_only'
        ? [Lock, ...forCompany(props.error?.details)]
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
          <Button type="button" variant={next ? 'outline' : 'default'} onClick={props.onClose}>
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

/** A share for people in a company whose key this Mac does not have: nothing is wrong with it. */
function forCompany(details: unknown): [title: string, text: string] {
  const { company, otherKey } = details as { company: string | null; otherKey: boolean };
  return [
    company
      ? `This session is for people at ${company}`
      : 'This session is for people in one company',
    otherKey
      ? 'If you work there, this Mac may not have the newest company key: ask your administrator. If not, ask the person who sent it to you.'
      : 'If you work there, open the link on your work Mac. If not, ask the person who sent it to you.',
  ];
}
