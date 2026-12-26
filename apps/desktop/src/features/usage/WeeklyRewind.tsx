import { money } from '@mesa/core/browser';
import { ChevronDown, ChevronRight } from 'lucide-react';
import { useState } from 'react';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useOpenInObsidian } from '@/features/vault/obsidian/useOpenInObsidian';
import { useCommand } from '@/lib/calls/useCommand';
import { compact } from './spend/format';

/** The folded Weekly Rewind; its notes and sessions load only once it is opened. */
export function WeeklyRewind(props: { onSession: (id: string) => void }) {
  const [open, setOpen] = useState(false);
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <section aria-label="Weekly rewind">
      <button
        type="button"
        aria-expanded={open}
        className="mb-2 flex items-center gap-1.5 text-sm font-medium text-muted-foreground hover:text-foreground"
        onClick={() => setOpen((last) => !last)}
      >
        <Chevron aria-hidden className="size-3" /> Weekly rewind
      </button>
      {open && <RewindBody onSession={props.onSession} />}
    </section>
  );
}

function RewindBody(props: { onSession: (id: string) => void }) {
  const rewind = useCommand('rewind.week');
  const { openNote } = useOpenInObsidian();
  const data = rewind.data;
  if (!data)
    return rewind.error ? (
      <RetryAlert
        title="The week could not be read"
        message={rewind.error.message}
        onRetry={rewind.refresh}
      />
    ) : (
      <div className="flex justify-center py-6">
        <Working>Reading your week</Working>
      </div>
    );
  return (
    <div
      data-testid="weekly-rewind"
      className="space-y-3 rounded-lg border bg-background p-4 text-sm"
    >
      <Muted size="xs">
        {data.from} to {data.through} ({data.timezone}). Seven local calendar days:{' '}
        {data.notes.length} meaningful notes, {data.sessions.length} ended sessions,{' '}
        {compact(data.usage.input)} input and {compact(data.usage.output)} output tokens,{' '}
        {money(data.usage.estimatedCostUsd)} estimated.
      </Muted>
      <div className="max-h-64 space-y-2 overflow-y-auto">
        {data.notes.map((note) => (
          <div key={note.id}>
            <Button
              variant="link"
              className="h-auto p-0 text-left"
              onClick={() => void openNote(note.path)}
            >
              {note.summary}
            </Button>
            <Muted size="xs">
              {note.kind} · {note.path}
            </Muted>
          </div>
        ))}
        {data.sessions.map((session) => (
          <div key={session.id}>
            <Button
              variant="link"
              className="h-auto p-0"
              onClick={() => props.onSession(session.id)}
            >
              {session.name}
            </Button>
            <Muted size="xs">
              {session.project} · {session.agent} · {session.state}
            </Muted>
          </div>
        ))}
      </div>
      {data.missing.map((reason) => (
        <Muted key={reason} size="xs">
          Missing data: {reason}
        </Muted>
      ))}
    </div>
  );
}
