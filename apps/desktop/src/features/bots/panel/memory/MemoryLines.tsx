import type { BotMemory } from '@mesa/core';
import { lineDay } from '@mesa/core/browser';
import { Plus } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { MemoryRow } from './MemoryRow';
import type { Memory, ShownLine } from './useBotMemory';

/** What the longest line may be (rust/mesa-core/src/bots/note/memory.rs). */
export const FACT_CHARS = 500;

/** The bot's lines, newest first, then those its brief has no room for, then the archived ones. */
export function MemoryLines({ memory, data }: { memory: Memory; data: BotMemory }) {
  // Held here by what the line says, as a row moves when the bot changes another one.
  const [draft, setDraft] = useState<{ of: string; text: string }>();
  const lines = [...data.lines].reverse();
  const same = (line: ShownLine) => lines.filter((each) => each.line === line.line);
  const rows = (shown: readonly ShownLine[]) =>
    shown.map((line) => {
      const of = `${same(line).indexOf(line)} ${line.line}`;
      return (
        <MemoryRow
          key={of}
          line={line}
          memory={memory}
          draft={draft?.of === of ? draft.text : undefined}
          onDraft={(text) => setDraft(text === undefined ? undefined : { of, text })}
        />
      );
    });
  return (
    <div className="space-y-4">
      <AddLine memory={memory} />
      {lines.length === 0 && (
        <Muted>Nothing yet. It saves a line when you correct it or tell it what you prefer.</Muted>
      )}
      <ul aria-label="Lines">{rows(lines.filter((line) => line.fits))}</ul>
      {data.leftOut > 0 && (
        <section aria-label="Lines that do not fit" className="space-y-1">
          <p className="text-state-waiting text-xs">
            {data.leftOut === 1
              ? 'The oldest line no longer fits, so new conversations start without it.'
              : `The ${data.leftOut} oldest lines no longer fit, so new conversations start without them.`}
          </p>
          <ul>{rows(lines.filter((line) => !line.fits))}</ul>
        </section>
      )}
      {data.archived.length > 0 && (
        <FoldGroup name="Archived" count={data.archived.length} folded>
          <ul>
            {[...data.archived].reverse().map((line, at) => (
              // Two archived lines may say the same, and none ever changes place here.
              // biome-ignore lint/suspicious/noArrayIndexKey: see above
              <li key={at} className="py-1.5 text-sm">
                <p className="break-words">{line.text}</p>
                {line.more && <Muted className="whitespace-pre-wrap">{line.more.trim()}</Muted>}
                <Muted size="xs" className="break-words">
                  {[line.date && lineDay(line.date), line.became].filter(Boolean).join(', ')}
                </Muted>
              </li>
            ))}
          </ul>
        </FoldGroup>
      )}
    </div>
  );
}

function AddLine({ memory }: { memory: Memory }) {
  const [text, setText] = useState('');
  return (
    <form
      className="flex items-center gap-1.5"
      onSubmit={async (event) => {
        event.preventDefault();
        if (text.trim() && (await memory.add(text.trim()))) setText('');
      }}
    >
      <Input
        aria-label="New line"
        placeholder="Tell it something to remember"
        maxLength={FACT_CHARS}
        value={text}
        onChange={({ target }) => setText(target.value)}
      />
      <IconButton
        type="submit"
        label="Add line"
        icon={Plus}
        disabled={memory.acting || !text.trim()}
      />
    </form>
  );
}
