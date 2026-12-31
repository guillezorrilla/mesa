import { Boxes } from 'lucide-react';
import { useState } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { CollectionOverview } from './CollectionOverview';
import { AuthorizationPanel } from './editor/AuthorizationPanel';
import { PairTable } from './editor/PairTable';
import { VariableFields } from './editor/variables/VariableFields';
import { usePostmanExport } from './import/usePostmanExport';
import { useBrowserTest } from './local/useBrowserTest';
import { requestFolders } from './requestFolders';
import { CollectionRunner } from './runner/CollectionRunDialog';
import { canShareTemplates } from './sharing/useSharing';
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
  const browserTest = useBrowserTest(c);
  if (!c) return null;
  const canExport = canShareTemplates(c);
  const rule =
    c.authorization && Object.hasOwn(c.authorization, folder) ? c.authorization[folder] : undefined;
  const folders = new Set(Object.keys(c.authorization ?? {}));
  if (s.collectionTab === 'authorization')
    for (const path of requestFolders(c.requests)) folders.add(path);
  return (
    <>
      <div className="space-y-3 border-b px-5 pt-5 pb-1">
        <div className="flex flex-wrap items-center gap-2">
          <Boxes className="size-5 text-state-waiting" />
          <h2 className="truncate font-semibold text-lg">{c.name}</h2>
          <span className="ml-auto whitespace-nowrap text-muted-foreground text-xs">
            {c.requests.length} requests
          </span>
          <Button
            size="sm"
            variant="outline"
            title={
              canExport
                ? 'Replace names, URLs and values with placeholders. Review disabled headers before sending.'
                : 'Postman templates support HTTP collections without scripts or runner hooks.'
            }
            disabled={acting || !canExport}
            onClick={() => void template(c)}
          >
            Copy Postman v2.1 template
          </Button>
          {browserTest && (
            <Button
              size="sm"
              variant="outline"
              title="Open the captured pages in Playwright and expect the same API calls. Mesa does not run the file."
              disabled={browserTest.acting}
              onClick={() => void browserTest.write()}
            >
              Save browser test
            </Button>
          )}
          <CollectionRunner collection={c} environment={s.active} disabled={s.busy} />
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
            <VariableFields variables={s.variables}>
              <AuthorizationPanel
                key={folder}
                headers={rule && typeof rule !== 'string' ? [rule] : []}
                auth={
                  !rule ? 'inherit' : typeof rule === 'string' && rule !== 'none' ? rule : undefined
                }
                inherited="Use the nearest parent rule. Sending stops if no rule is configured."
                onChange={(rows, scheme) => {
                  const next =
                    scheme === 'inherit' ? undefined : (scheme ?? rows[0] ?? ('none' as const));
                  const authorization = { ...c.authorization };
                  delete authorization[folder];
                  s.edit({
                    ...c,
                    authorization: next ? { ...authorization, [folder]: next } : authorization,
                  });
                }}
              />
            </VariableFields>
          </section>
        ) : (
          <section className="space-y-3 p-5">
            <p className="text-muted-foreground">
              Use {'{{key}}'} in the URL, headers or body. The active environment overrides these
              values. Tokens and other credentials are saved encrypted on this Mac.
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
