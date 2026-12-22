import type { NoteProposalLook } from '@mesa/core';
import { useEffect, useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { LibraryChange } from '@/features/library/LibraryChange';
import { useAct } from '@/lib/useAct';
import { useCall } from '@/lib/useCommand';
import { useDebouncedValue } from '@/lib/useDebouncedValue';
import { isCompanyPath, plainPath } from './companyPath';

/**
 * A person's own note, or their change to one of the company's, as a pull request. They may edit the text
 * here, which changes neither vault, and read every line that would leave this Mac.
 */
export function ProposeNoteDialog({ note, onClose }: { note: string; onClose: () => void }) {
  const call = useCall();
  const { act, acting } = useAct();
  const change = isCompanyPath(note);
  const [text, setText] = useState<string>();
  const [to, setTo] = useState<string>();
  const [title, setTitle] = useState('');
  const [why, setWhy] = useState('');
  const [looks, setLooks] = useState(0);
  const [read, setRead] = useState<{ of: string; look: NoteProposalLook }>();
  const [error, setError] = useState<string>();
  const [sent, setSent] = useState<{ number: number; url: string }>();
  const wanted = JSON.stringify({ note, text, to, looks });
  const asked = useDebouncedValue(wanted, 200);
  useEffect(() => {
    let current = true;
    const { looks: _, ...given } = JSON.parse(asked);
    void call('library.proposeNoteCheck', given).then((reply) => {
      if (!current) return;
      if (reply.ok) setRead({ of: asked, look: reply.data });
      else setError(reply.error.message);
    });
    return () => {
      current = false;
    };
  }, [call, asked]);
  const look = read?.look;
  const company = look?.company ?? 'your company';
  if (sent)
    return (
      <ActionDialog
        testId="propose-note-sent"
        title={`Pull request ${sent.number} is open`}
        description={`When it is approved and merged there, everyone at ${company} can find it.`}
        finished
        submit={{ label: 'Done', testId: 'propose-note-done', disabled: false }}
        onSubmit={onClose}
        onCancel={onClose}
      >
        <ExternalLink href={sent.url}>{sent.url}</ExternalLink>
      </ActionDialog>
    );
  const send = () =>
    act(async () => {
      if (!look) return undefined;
      setError(undefined);
      const reply = await call('library.proposeNote', {
        note,
        text,
        to,
        seen: look.id,
        title,
        why,
      });
      if (reply.ok) setSent(reply.data);
      else {
        setError(reply.error.message);
        // What was read may have changed since: it is shown again before it can be sent.
        setLooks((n) => n + 1);
      }
      return undefined;
    });
  return (
    <ActionDialog
      testId="propose-note"
      title={change ? `Change this for everyone at ${company}?` : `Propose this to ${company}?`}
      description="It opens a pull request with this text, your reason and your name. Your own notes stay as they are."
      size="list"
      note="Whoever can open the library can read it, for good."
      submit={{
        label: acting ? 'Sending...' : 'Open the pull request',
        testId: 'propose-note-send',
        disabled: acting || !why.trim() || read?.of !== wanted || look?.files.length === 0,
      }}
      onSubmit={() => void send()}
      onCancel={onClose}
    >
      {error && (
        <p role="alert" className="break-words text-destructive text-sm">
          {error}
        </p>
      )}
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
          <section aria-label="What leaves this Mac" className="space-y-2">
            <h3 className="font-medium text-sm">What leaves this Mac</h3>
            {change && look.files.length === 0 ? (
              <Muted>Nothing yet. Change the text above.</Muted>
            ) : (
              <LibraryChange files={look.files} />
            )}
          </section>
        </>
      )}
      <div className="grid gap-1.5">
        <Label htmlFor="propose-note-title">What it changes, in one line</Label>
        <Input
          id="propose-note-title"
          maxLength={100}
          placeholder={`Change ${plainPath(note).split('/').at(-1)?.replace(/\.md$/, '')}`}
          value={title}
          onChange={({ target }) => setTitle(target.value)}
        />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor="propose-note-why">Why is it good for others?</Label>
        <Textarea
          id="propose-note-why"
          rows={3}
          value={why}
          onChange={({ target }) => setWhy(target.value)}
        />
      </div>
    </ActionDialog>
  );
}
