import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { LibraryChange } from '@/features/library/proposal/LibraryChange';
import { ProposalDialog } from '@/features/library/proposal/ProposalDialog';
import { useProposalLook } from '@/features/library/proposal/useProposalLook';
import { useCall } from '@/lib/calls/useCommand';
import { PlaceText } from '@/lib/place/PlaceText';
import { usePlace } from '@/lib/place/usePlace';
import { wordsOn } from '@/lib/place/words';
import { isCompanyPath, noteName, plainPath } from './companyPath';

/**
 * A person's own note, or their change to one of the company's, as a pull request. They may edit the text
 * here, which changes neither vault, and read every line that would leave this Mac.
 */
export function ProposeNoteDialog({ note, onClose }: { note: string; onClose: () => void }) {
  const call = useCall();
  const { machine } = usePlace();
  const change = isCompanyPath(note);
  const [text, setText] = useState<string>();
  const [to, setTo] = useState<string>();
  const given = { note, text, to };
  const looked = useProposalLook('library.proposeNoteCheck', given);
  const { look, error, setError } = looked;
  const company = look?.company ?? 'your company';
  return (
    <ProposalDialog
      ids={{
        dialog: 'propose-note',
        send: 'propose-note-send',
        sent: 'propose-note-sent',
        fields: 'propose-note',
      }}
      title={change ? `Change this for everyone at ${company}?` : `Propose this to ${company}?`}
      description="It opens a pull request with this text, your reason and your name. Your own notes stay as they are."
      after={`When it is approved and merged there, everyone at ${company} can find it.`}
      why="Why is it good for others?"
      placeholder={`${look?.new ? 'Add' : 'Change'} ${noteName(note)}`}
      look={looked}
      blocked={!looked.fresh || look?.files.length === 0}
      send={(words) => look && call('library.proposeNote', { ...given, seen: look.id, ...words })}
      onClose={onClose}
    >
      <ErrorLine className="break-words">{error}</ErrorLine>
      {!look && !error && <Muted>Reading your note...</Muted>}
      {look && (
        <>
          <div className="grid gap-1.5">
            <Label htmlFor="propose-note-text">The text</Label>
            <Textarea
              id="propose-note-text"
              className="max-h-64 font-mono text-xs"
              value={text ?? look.text}
              onChange={({ target }) => {
                setError(undefined);
                setText(target.value);
              }}
            />
          </div>
          {!change && (
            <div className="grid gap-1.5">
              <Label htmlFor="propose-note-to">Its place in the company's notes</Label>
              <Input
                id="propose-note-to"
                className="font-mono text-xs"
                value={to ?? plainPath(look.path)}
                onChange={({ target }) => {
                  setError(undefined);
                  setTo(target.value);
                }}
              />
              {!look.new && (
                <p className="text-state-waiting text-xs">
                  {company} has a note there already. Yours would take its place.
                </p>
              )}
            </div>
          )}
          <section aria-label={wordsOn('What leaves this Mac', machine)} className="space-y-2">
            <h3 className="font-medium text-sm">
              <PlaceText>What leaves this Mac</PlaceText>
            </h3>
            {change && look.files.length === 0 ? (
              <Muted>Nothing yet. Change the text above.</Muted>
            ) : (
              <LibraryChange files={look.files} />
            )}
          </section>
        </>
      )}
    </ProposalDialog>
  );
}
