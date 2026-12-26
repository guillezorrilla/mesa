import type { SourceRow } from '@mesa/core';
import { describeSource } from '@mesa/core/browser';
import { FolderTree } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { ConnectButton } from '@/features/sources/ConnectButton';
import { SOURCE_MARKS } from '@/features/sources/sourceMarks';
import type { CommandState } from '@/lib/calls/useCommand';
import type { DataOf } from '@/lib/client';

/**
 * One card per Source (`mesa sources list`): its label, its connection, and the action that
 * fits: Browse when connected, Connect when not, Reconnect when it needs reconnecting.
 */
export function SourceCards(props: {
  sources: CommandState<DataOf<'sources.list'>>;
  acting: boolean;
  onBrowse: (source: SourceRow) => void;
}) {
  return (
    <ul className="grid gap-3 sm:grid-cols-2">
      {(props.sources.data?.sources ?? []).map((source) => {
        const { icon: Icon, tint } = SOURCE_MARKS[source.id];
        return (
          <li
            key={source.id}
            data-testid="source-card"
            className="flex items-start gap-3 rounded-lg border bg-card/40 p-3"
          >
            <Icon aria-hidden className={`mt-0.5 size-4 shrink-0 ${tint}`} />
            <div className="min-w-0 flex-1 space-y-1">
              <div className="font-medium text-sm">{source.label}</div>
              <Muted size="xs">{describeSource(source)}</Muted>
            </div>
            {source.status === 'connected' ? (
              <Button
                size="sm"
                variant="secondary"
                disabled={props.acting}
                onClick={() => props.onBrowse(source)}
              >
                <FolderTree aria-hidden /> Browse {source.label}
              </Button>
            ) : (
              <ConnectButton
                source={source}
                variant="secondary"
                disabled={props.acting}
                onDone={props.sources.refresh}
              />
            )}
          </li>
        );
      })}
    </ul>
  );
}
