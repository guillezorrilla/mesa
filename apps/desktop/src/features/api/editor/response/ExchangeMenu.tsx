import { BookmarkCheck, ChevronDown, History, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { Exchanges } from './useExchanges';

export function ExchangeMenu({ exchanges: s }: { exchanges: Exchanges }) {
  const [confirm, show] = useState(false);
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="sm" aria-label="Response history">
            <History />
            History
            <ChevronDown />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="max-h-72 overflow-auto">
          <DropdownMenuLabel>Responses for this request</DropdownMenuLabel>
          {s.entries.map((row, i) => (
            <DropdownMenuItem key={row.id} onSelect={() => s.select(row.id)}>
              #{s.entries.length - i} {row.method} {row.response?.status ?? 'Failed'}{' '}
              {row.pinned && <BookmarkCheck />}
              <span className="ml-auto pl-4 text-muted-foreground">
                {row.environment}
                {row.response ? ` / ${row.response.elapsedMs} ms` : ''}
              </span>
            </DropdownMenuItem>
          ))}
          <DropdownMenuLabel className="text-xs text-muted-foreground">
            Last {s.limit} attempts and up to {s.limit} pins in memory until reload
          </DropdownMenuLabel>
          <DropdownMenuItem disabled={s.busy} onSelect={() => show(true)}>
            <Trash2 />
            Clear all history
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {confirm && (
        <ActionDialog
          title="Clear all history?"
          description="Remove every response and pinned example in this open studio, across all workspaces."
          testId="clear-history"
          onCancel={() => show(false)}
          onSubmit={() => {
            s.clear();
            show(false);
          }}
          submit={{
            label: 'Clear history',
            testId: 'clear-responses',
            disabled: s.busy,
            variant: 'destructive',
          }}
        />
      )}
    </>
  );
}
