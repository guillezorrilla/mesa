import { GitPullRequestArrow } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useOptional } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { NoteMarkdown } from '../NoteMarkdown';
import { useVaultRefresh } from '../useVaultLook';
import { noteName, plainPath } from './companyPath';
import { ProposeNoteDialog } from './ProposeNoteDialog';

const day = (at: string, now: number) =>
  new Date(at).toLocaleDateString('en-US', {
    month: 'long',
    day: 'numeric',
    year: new Date(at).getFullYear() === new Date(now).getFullYear() ? undefined : 'numeric',
  });

/** One company note: whose it is, who changed it last, and its text, which only a proposal changes. */
export function CompanyNoteView(props: {
  path: string;
  looks: number;
  onSelect: (path: string) => void;
}) {
  const now = useNow();
  const { path, looks, onSelect } = props;
  const { data: note, error, busy, refresh } = useOptional('library.note', { path });
  const [changing, setChanging] = useState(false);
  useVaultRefresh(looks, busy, refresh);
  const said = error
    ? `${plainPath(path)} could not be read: ${error.message}.`
    : !note && `Reading ${plainPath(path)}...`;
  return (
    <article data-testid="company-note" className="min-w-0 flex-1 overflow-y-auto p-6">
      {said && <Muted role="status">{said}</Muted>}
      {note && !error && (
        <div className="space-y-5">
          <header className="flex items-start justify-between gap-4">
            <div className="min-w-0 space-y-1">
              <h3 className="break-words font-semibold text-lg">{noteName(path)}</h3>
              <Muted size="xs">
                From {note.company}. You and your agents can read it.
                {note.changed &&
                  ` Last changed ${day(note.changed.at, now)} by ${note.changed.by}.`}
              </Muted>
            </div>
            <Button size="sm" variant="outline" onClick={() => setChanging(true)}>
              <GitPullRequestArrow aria-hidden /> Change
            </Button>
          </header>
          <div className="border-t pt-5">
            <NoteMarkdown body={note.body} links={note.links} onSelect={onSelect} />
          </div>
        </div>
      )}
      {changing && <ProposeNoteDialog note={path} onClose={() => setChanging(false)} />}
    </article>
  );
}
