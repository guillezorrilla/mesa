import { Boxes } from 'lucide-react';
import { useState } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { CollectionOverview } from './CollectionOverview';
import { AuthorizationPanel } from './editor/AuthorizationPanel';
import { PairTable } from './editor/PairTable';
import { usePostmanExport } from './import/usePostmanExport';
import { folderParts } from './requestFolders';
import type { Studio } from './useStudio';

export function CollectionPanel({
  studio: s,
  add,
}: {
  studio: Studio;
  add: (folder: string) => void;
}) {
  const [folder, setFolder] = useState('');
  const { acting, template } = usePostmanExport();
  const c = s.collection;
  if (!c) return null;
  const header =
    c.authorization && Object.hasOwn(c.authorization, folder) ? c.authorization[folder] : undefined;
  const folders = new Set(Object.keys(c.authorization ?? {}));
  if (s.collectionTab === 'authorization')
    for (const request of c.requests) {
      const parts = folderParts(request.folder);
      for (let i = 1; i <= parts.length; i++) folders.add(parts.slice(0, i).join('/'));
    }
  return (
    <>
      <div className="space-y-3 border-b px-5 pt-5 pb-1">
        <div className="flex items-center gap-2">
          <Boxes className="size-5 text-state-waiting" />
          <h2 className="truncate font-semibold text-lg">{c.name}</h2>
          <span className="ml-auto whitespace-nowrap text-muted-foreground text-xs">
            {c.requests.length} requests
          </span>
          <Button
            size="sm"
            variant="outline"
            title="Replace names, URLs and values with placeholders. Review disabled headers before sending."
            disabled={acting}
            onClick={() => void template(c)}
          >
            Copy Postman v2.1 template
          </Button>
        </div>
        <TabLine
          label="Collection"
          look="pill"
          tabs={[
            ['overview', 'Overview'],
            ['variables', 'Variables'],
            ['authorization', 'Authorization'],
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
        ) : s.collectionTab === 'authorization' ? (
          <section className="space-y-3 p-5">
            <NativeSelect
              aria-label="Authorization scope"
              value={folder}
              onChange={(event) => setFolder(event.target.value)}
            >
              <option value="">Collection</option>
              {[...folders].filter(Boolean).map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </NativeSelect>
            <p className="text-muted-foreground">
              Requests set to Inherit use the closest configured folder, then the collection.
            </p>
            <AuthorizationPanel
              key={folder}
              headers={header ? [header] : []}
              onChange={(rows) => {
                const authorization = { ...c.authorization };
                delete authorization[folder];
                s.edit({
                  ...c,
                  authorization: rows[0] ? { ...authorization, [folder]: rows[0] } : authorization,
                });
              }}
            />
          </section>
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
