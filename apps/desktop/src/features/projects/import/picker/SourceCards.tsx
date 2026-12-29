import type { SourceRow } from '@mesa/core';
import { describeSource } from '@mesa/core/browser';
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
    <ul className="divide-y">
      {(props.sources.data?.sources ?? []).map((source) => {
        const { icon: Icon, tint } = SOURCE_MARKS[source.id];
        return (
          <li key={source.id} data-testid="source-card" className="flex items-center gap-3 py-3">
            <Icon aria-hidden className={`mt-0.5 size-4 shrink-0 ${tint}`} />
            <div className="min-w-0 flex-1 space-y-1">
              <div className="font-medium text-sm">{source.label}</div>
              <Muted size="xs">{describeSource(source)}</Muted>
            </div>
            {source.status === 'connected' ? (
              <Button
                size="sm"
                aria-label={`Browse ${source.label}`}
                variant="outline"
                disabled={props.acting}
                onClick={() => props.onBrowse(source)}
              >
                Browse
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
