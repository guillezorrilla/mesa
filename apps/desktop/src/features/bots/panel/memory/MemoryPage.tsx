import type { Bot } from '@mesa/core';
import { ArrowLeft, FileText } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { RetryAlert } from '@/components/status/RetryAlert';
import { ABOVE_TOAST } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { useNavigate } from '@/lib/window/useNavigate';
import { botLabel } from '../../botName';
import { MemoryHistory } from './MemoryHistory';
import { MemoryLines } from './MemoryLines';
import { MemoryUpkeep } from './MemoryUpkeep';
import { useBotMemory } from './useBotMemory';

/** What the bot remembers, in the place of the panel's lists: read, fixed, undone and tidied. */
export function MemoryPage({ bot, onBack }: { bot: Bot; onBack: () => void }) {
  const memory = useBotMemory(bot.name);
  const navigate = useNavigate();
  const [view, setView] = useState<'lines' | 'history'>('lines');
  const { data, error, refresh } = memory;
  const label = botLabel(bot.name);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center justify-between gap-2 px-2 pt-2 pb-1">
        <Button
          size="sm"
          variant="ghost"
          className="min-w-0 shrink text-muted-foreground"
          onClick={onBack}
        >
          <ArrowLeft aria-hidden />
          <span className="truncate">Back to {label}</span>
        </Button>
        {data && navigate && (
          <Button
            size="sm"
            variant="ghost"
            className="text-muted-foreground"
            onClick={() => navigate({ kind: 'vault', path: data.note })}
          >
            <FileText aria-hidden /> Open note
          </Button>
        )}
      </div>
      <div className={cn('min-h-0 flex-1 space-y-6 overflow-y-auto px-4 pt-2 pb-6', ABOVE_TOAST)}>
        <header className="space-y-1">
          <h2 className="font-semibold text-base">Memory</h2>
          <Muted>
            {label} starts each conversation with{' '}
            {data?.leftOut
              ? `the newest ${data.lines.length - data.leftOut} of its ${data.lines.length} lines`
              : 'these lines'}
            .
          </Muted>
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
    </div>
  );
}
