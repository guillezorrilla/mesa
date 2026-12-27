import type { SessionRecord } from '@mesa/core';

import { TextLink } from '@/components/controls/TextLink';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { useOpenInObsidian } from '@/features/vault/obsidian/useOpenInObsidian';

/** A session's Vault capture as its record keeps it: running, the notes it saved, or why none. */
export function VaultCaptureField(props: {
  capture?: SessionRecord['capture'];
  retry: () => void;
  retrying: boolean;
  error?: string;
}) {
  const { capture } = props;
  const { openNote } = useOpenInObsidian();
  if (!capture) return <>None yet: a capture runs at a turn's end once enough is said</>;
  if (capture.state === 'running') return <>Running</>;
  if (capture.state === 'failed')
    return (
      <div className="grid gap-1">
        <ErrorLine>Failed: {props.error ?? capture.reason ?? 'no reason given'}</ErrorLine>
        <Button size="sm" variant="outline" disabled={props.retrying} onClick={props.retry}>
          {props.retrying ? 'Retrying...' : 'Try again'}
        </Button>
      </div>
    );
  const notes = capture.notes ?? [];
  if (!notes.length) return <>Nothing durable to save</>;
  return (
    <ul className="grid gap-1">
      {notes.map((note) => (
        <li key={note} className="break-all font-mono">
          <TextLink
            href={note}
            aria-label={`Open ${note} in Obsidian`}
            onOpen={() => void openNote(note)}
          >
            {note}
          </TextLink>
        </li>
      ))}
    </ul>
  );
}
