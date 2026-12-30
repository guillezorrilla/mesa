import { Boxes } from 'lucide-react';
import { TabLine } from '@/components/controls/TabLine';
import { CollectionOverview } from './CollectionOverview';
import { PairTable } from './editor/PairTable';
import type { Studio } from './useStudio';

export function CollectionPanel({
  studio: s,
  add,
}: {
  studio: Studio;
  add: (folder: string) => void;
}) {
  const c = s.collection;
  if (!c) return null;
  return (
    <>
      <div className="space-y-3 border-b px-5 pt-5 pb-1">
        <div className="flex items-center gap-2">
          <Boxes className="size-5 text-state-waiting" />
          <h2 className="truncate font-semibold text-lg">{c.name}</h2>
          <span className="ml-auto whitespace-nowrap text-muted-foreground text-xs">
            {c.requests.length} requests
          </span>
        </div>
        <TabLine
          label="Collection"
          look="pill"
          tabs={[
            ['overview', 'Overview'],
            ['variables', 'Variables'],
          ]}
          value={s.collectionTab}
          onChange={(tab) => s.select(c.id, tab)}
        />
      </div>
      <div className="min-h-0 flex-1 overflow-auto">
        {s.collectionTab === 'overview' ? (
          <CollectionOverview
            collection={c}
            results={s.results}
            onNew={add}
            onOpen={s.open}
            onDescription={(description) => s.edit({ ...c, description })}
          />
        ) : (
          <section className="space-y-3 p-5">
            <p className="text-muted-foreground">
              Use {'{{key}}'} in the URL, headers or body. The active environment overrides these
              values.
            </p>
            <PairTable
              maskValues
              rows={c.variables}
              onChange={(variables) => s.edit({ ...c, variables })}
            />
          </section>
        )}
      </div>
    </>
  );
}
