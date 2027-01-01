import type { Bot } from '@mesa/core';
import { FileText } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useNavigate } from '@/lib/window/useNavigate';
import { botLabel } from '../../botName';
import { MemoryHistory } from './MemoryHistory';
import { MemoryLines } from './MemoryLines';
import { MemoryUpkeep } from './MemoryUpkeep';
import { useBotMemory } from './useBotMemory';

/** What the bot remembers, a page of its settings: read, fixed, undone and tidied. */
export function MemoryPage({ bot, onChanged }: { bot: Bot; onChanged: () => Promise<void> }) {
  const memory = useBotMemory(bot.name, onChanged);
  const navigate = useNavigate();
  const [view, setView] = useState<'lines' | 'history'>('lines');
  const { data, error, refresh } = memory;
  const label = botLabel(bot.name);
  return (
    <div className="space-y-6 px-4">
      <header className="space-y-1">
        <Muted>
          {label} starts each conversation with{' '}
          {data?.leftOut
            ? `the newest ${data.lines.length - data.leftOut} of its ${data.lines.length} lines`
            : 'these lines'}
          .
        </Muted>
        {data && navigate && (
          <Button
            size="sm"
            variant="ghost"
            className="-ml-2.5 text-muted-foreground"
            onClick={() => navigate({ kind: 'vault', path: data.note })}
          >
            <FileText aria-hidden /> Open note
          </Button>
        )}
      </header>
      {error && !data && (
        <RetryAlert title="Could not read its memory" message={error.message} onRetry={refresh} />
      )}
      {!data && !error && <Muted>Loading its memory...</Muted>}
      {data && (
        <>
          <MemoryUpkeep
            bot={bot}
            memory={data}
            onChanged={refresh}
            onReview={() => setView('history')}
          />
          <div className="space-y-3">
            <SegmentedControl<'lines' | 'history'>
              label="Show"
              className="w-fit"
              options={[
                ['lines', 'What it knows'],
                ['history', 'History'],
              ]}
              value={view}
              onChange={setView}
            />
            {view === 'lines' ? (
              <MemoryLines memory={memory} data={data} />
            ) : (
              <MemoryHistory
                bot={label}
                changes={data.changes}
                disabled={memory.acting}
                onUndo={memory.undo}
              />
            )}
          </div>
        </>
      )}
    </div>
  );
}
