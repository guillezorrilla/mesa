import { GitPullRequestArrow } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { useOptional } from '@/lib/calls/useCommand';
import { ProposeNoteDialog } from './ProposeNoteDialog';

/** Offers one of the person's own notes to their company, where the profile is in a library. */
export function ProposeOwnNote({ path }: { path: string }) {
  const library = useOptional('library.status').data;
  const [open, setOpen] = useState(false);
  if (!library?.joined) return null;
  return (
    <>
      <Button size="sm" variant="outline" onClick={() => setOpen(true)}>
        <GitPullRequestArrow aria-hidden /> Propose to {library.name}
      </Button>
      {open && <ProposeNoteDialog note={path} onClose={() => setOpen(false)} />}
    </>
  );
}
