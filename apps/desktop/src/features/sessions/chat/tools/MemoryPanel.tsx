import { use, useState } from 'react';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { VaultSearchResults } from '@/features/vault/browse/VaultSearchResults';
import { useCommand } from '@/lib/calls/useCommand';
import { useKept } from '@/lib/keptValue';
import { MessageContext } from '../actions/useMessageActions';

export function MemoryPanel({ project, back }: { project?: string; back: () => void }) {
  const a = use(MessageContext);
  const [mode, choose] = useKept(a ? `${a.key}.memoryMode` : undefined);
  const [note, save] = useKept(a ? `${a.key}.memory` : undefined);
  const [text, change] = useState('');
  const [path, select] = useState('');
  const current = mode ?? 'Persistent';
  const attach = (body: string) => {
    a?.insert.current?.(body);
    back();
  };
  return (
    <>
      <SectionLabel>Chat memory</SectionLabel>
      <div className="flex flex-wrap gap-1">
        {['Persistent', 'Incognito', 'Temporary'].map((m) => (
          <Button
            key={m}
            size="sm"
            aria-pressed={current === m}
            variant={current === m ? 'secondary' : 'ghost'}
            onClick={() => choose(m)}
          >
            {m}
          </Button>
        ))}
      </div>
      <Muted>
        {current === 'Persistent'
          ? 'Keep a note for this chat on this device and search project knowledge.'
          : current === 'Incognito'
            ? 'Look up existing knowledge without saving new notes here.'
            : 'Hide saved notes and vault search in this chat.'}{' '}
        These controls apply only to this panel. Session history, agent memory and vault capture are
        unchanged.
      </Muted>
      {current !== 'Temporary' && (
        <>
          {(current === 'Persistent' || note) && (
            <>
              <Textarea
                aria-label="Chat memory"
                rows={4}
                placeholder="Remember for this chat..."
                readOnly={current !== 'Persistent'}
                value={note ?? ''}
                onChange={(e) => save(e.target.value || undefined)}
              />
              {note && (
                <Button size="sm" variant="outline" onClick={() => attach(note)}>
                  Add note to draft
                </Button>
              )}
            </>
          )}
          <SectionLabel>Knowledge</SectionLabel>
          <Input
            aria-label="Search knowledge"
            placeholder="Search project memory..."
            value={text}
            onChange={(e) => {
              change(e.target.value);
              select('');
            }}
          />
          {path && <Knowledge key={path} path={path} attach={attach} />}
          {text.trim() && (
            <VaultSearchResults
              looks={0}
              text={text.trim()}
              project={project}
              all={false}
              selected={path}
              onSelect={select}
            />
          )}
        </>
      )}
    </>
  );
}
function Knowledge({ path, attach }: { path: string; attach: (body: string) => void }) {
  const { data, error } = useCommand('vault.read', { path });
  if (error) return <ErrorLine>{error.message}</ErrorLine>;
  if (!data) return <Muted>Reading...</Muted>;
  if (data.preview !== 'markdown') return <Muted>Choose a Markdown note to add its text.</Muted>;
  return (
    <>
      <p className="max-h-52 overflow-auto whitespace-pre-wrap break-words">{data.body}</p>
      <Button size="sm" onClick={() => attach(`${path}\n${data.body}`)}>
        Add to draft
      </Button>
    </>
  );
}
