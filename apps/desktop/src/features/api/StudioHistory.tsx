import { History } from 'lucide-react';
import { MenuRow } from '@/components/controls/MenuRow';
import { CenteredState } from '@/components/status/CenteredState';
import { methodColor } from './editor/methodColor';
import type { Studio } from './useStudio';

export function StudioHistory({ studio: s, query }: { studio: Studio; query: string }) {
  const rows = s.exchanges.recent.map((entry) => {
    const collection = s.workspace.collections.find((c) =>
      c.requests.some((r) => r.id === entry.requestId),
    );
    const request = collection?.requests.find((r) => r.id === entry.requestId);
    if (!request || request.client) return null;
    const status = entry.response?.status ?? 'Failed';
    const path = [collection?.name, request.folder].filter(Boolean).join('/');
    if (![path, entry.method, request.name, status].join(' ').toLowerCase().includes(query))
      return null;
    return (
      <MenuRow
        key={entry.id}
        aria-current={s.last === entry}
        className="h-auto flex-col items-stretch gap-1 py-2 text-[13px] aria-current:bg-picked"
        onClick={() => {
          s.open(request);
          s.exchanges.select(entry.id);
        }}
      >
        <span className="flex items-center gap-2">
          <span className={`font-mono text-[11px] font-semibold ${methodColor(entry.method)}`}>
            {entry.method}
          </span>
          <span className="truncate">{request.name}</span>
          <span className="ml-auto tabular-nums">{status}</span>
        </span>
        <span className="flex justify-between gap-2 text-muted-foreground text-xs">
          <span className="truncate">{path}</span>
          {entry.response && <span>{Math.round(entry.response.elapsedMs)} ms</span>}
        </span>
      </MenuRow>
    );
  });
  return (
    <div className="flex-1 overflow-auto px-2">
      {rows.some(Boolean) ? (
        rows
      ) : (
        <CenteredState
          icon={History}
          title={query ? 'No matches' : 'No history'}
          message={
            query ? 'Try a different filter.' : 'Send a request in this environment to see it here.'
          }
        />
      )}
    </div>
  );
}
