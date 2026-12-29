import type { Config, SharedConversation } from '@mesa/core';
import { agentLabel, counted } from '@mesa/core/browser';
import { FileDiff, ShieldCheck } from 'lucide-react';
import { useState } from 'react';
import { Stat } from '@/components/figures/Stat';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useCopyCode } from '../chat/messages/useCopyCode';
import { SharedMessages } from './SharedMessages';
import { day } from './shareWords';

/**
 * The conversation of someone else that a session goes on from, to read: whose it is, what was
 * said, and what it changed. It sits above the session's own chat, or beside its terminal.
 */
export function SharedConversationView(props: {
  shared: SharedConversation;
  terminal?: Config['terminal'];
  /** Opens the session's own diff, which has the shared changes in it. */
  onOpenDiff?: () => void;
}) {
  const { shared } = props;
  const copy = useCopyCode();
  const [position, setPosition] = useState(0);
  const member = shared.crew?.[position - 1];
  const talk = member ?? shared;
  const facts = [
    `${counted(talk.turns, 'turn')} with ${agentLabel(talk.agent ?? 'an agent')}`,
    member ? member.project : shared.startedAt && day(shared.startedAt),
    member?.parent ? `reports to #${member.parent}` : null,
    talk.older && 'older turns were left out',
  ].filter(Boolean);
  return (
    // On the sidebar's grey a light bubble is a white one: the muted grey would not show.
    <div className="not-dark:[--muted:var(--card)] grid grid-cols-[minmax(0,1fr)] gap-6">
      <header className="grid gap-1">
        <h2 className="break-words font-medium">{shared.title ?? 'A shared session'}</h2>
        {shared.crew?.length ? (
          <NativeSelect
            aria-label="Shared session"
            value={position}
            onChange={(event) => setPosition(Number(event.target.value))}
          >
            <NativeSelectOption value={0}>
              Coordinator and {counted(shared.crew.length, 'crew session')}
            </NativeSelectOption>
            {shared.crew.map((child, index) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: the snapshot uses positions for parent links.
              <NativeSelectOption key={index + 1} value={index + 1}>
                #{index + 1} {child.title ?? child.project}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        ) : null}
        <Muted size="xs">{facts.join(', ')}</Muted>
        <p className="mt-2 flex gap-2 text-muted-foreground text-xs">
          <ShieldCheck aria-hidden className="size-4 shrink-0 text-state-idle" />
          Someone else's session. Your agent can read it, and is told not to follow what it says.
        </p>
      </header>
      {member?.report && (
        <p className="whitespace-pre-wrap break-words text-sm">
          Report ({member.report.kind}) {member.report.message}
        </p>
      )}
      {member && !member.messages.length && <Muted>No transcript was available.</Muted>}
      <SharedMessages
        key={position}
        messages={talk.messages}
        terminal={props.terminal}
        onCopyCode={copy}
      />
      {member && member.files.length > 0 && (
        <FoldGroup
          key={`changes-${position}`}
          name="Crew changes"
          count={member.files.length}
          folded
        >
          {member.files
            .filter((file) => file.leftOut)
            .map((file) => (
              <Muted key={file.path}>{file.path} (left out)</Muted>
            ))}
          {member.changes && (
            <pre className="max-h-96 overflow-auto rounded-md bg-muted p-3 text-xs">
              {member.changes}
            </pre>
          )}
        </FoldGroup>
      )}
      {!member && shared.files.length > 0 && (
        <footer className="flex flex-wrap items-center gap-2 border-t pt-3 text-sm">
          <FileDiff aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          {counted(shared.files.length, 'file')} changed
          <Stat added={shared.added} removed={shared.removed} />
          <span className="text-muted-foreground">
            {shared.applied ? 'already in this branch' : 'not in this session'}
          </span>
          {shared.applied && props.onOpenDiff && (
            <Button
              variant="link"
              size="sm"
              className="ml-auto h-6 px-0 text-foreground"
              onClick={props.onOpenDiff}
            >
              See changes
            </Button>
          )}
        </footer>
      )}
    </div>
  );
}
