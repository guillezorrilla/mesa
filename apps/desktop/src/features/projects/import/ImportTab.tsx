import type { ImportResult, SourceRow } from '@mesa/core';
import { RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { RetryAlert } from '@/components/status/RetryAlert';
import { type Message, said, useToast } from '@/components/status/Toast';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useOpenInObsidian } from '@/features/vault/obsidian/useOpenInObsidian';
import { SourceReviewNotice } from '@/features/vault/upkeep/SourceReviewNotice';
import { useAct } from '@/lib/calls/useAct';
import { CommandScope, useCommand, useRun } from '@/lib/calls/useCommand';
import { ImportedItems } from './ImportedItems';
import { ImportProgressPanel } from './ImportProgressPanel';
import { PasteLinkForm } from './PasteLinkForm';
import { SourceCards } from './picker/SourceCards';
import { SourcePickerDialog } from './picker/SourcePickerDialog';
import { useImportProgress } from './useImportProgress';

/** What an import says when it ends: what came in, and why no notes were written if none were. */
function outcome(result: ImportResult & { warning?: string }): Message {
  const summary = result.checked
    ? `Checked ${result.checked.length}, skipped ${result.skipped?.length}, refreshed ${result.refreshed?.length}`
    : `Imported ${result.items.map((item) => item.title).join(', ')}`;
  const what = result.notesRetried?.length
    ? `${summary}; retried notes for ${result.notesRetried.length}`
    : summary;
  if (result.notes && !result.notes.ok) {
    return { text: `${what}; notes not written: ${result.notes.reason}`, tone: 'alert' };
  }
  return said(what, result);
}

export function ImportTab(props: { project: string }) {
  const { project } = props;
  const config = useCommand('config.get');
  if (config.error)
    return (
      <RetryAlert
        title="Could not read the vault location"
        message={config.error.message}
        onRetry={config.refresh}
      />
    );
  if (!config.data) return <Working>Reading the vault location</Working>;
  const vault = config.data.vault;
  return (
    <CommandScope value={vault} key={vault}>
      <ProjectImports project={project} vault={vault} />
    </CommandScope>
  );
}

function ProjectImports({ project, vault }: { project: string; vault: string }) {
  const list = useCommand('imports.list', { project });
  const sources = useCommand('sources.list');
  const run = useRun();
  const { openNote } = useOpenInObsidian();
  const { acting, act } = useAct();
  const toast = useToast();
  // An import started here and not yet answered; its progress comes from `mesa import status`.
  const [starting, setStarting] = useState(false);
  const progress = useImportProgress(project, starting);
  const importing = starting || Boolean(progress);
  const [browsing, setBrowsing] = useState<SourceRow>();
  const [revision, setRevision] = useState(0);
  const [lastRefresh, setLastRefresh] = useState<string>();
  const settle = async (result: (ImportResult & { warning?: string }) | undefined) => {
    setRevision((n) => n + 1);
    await list.refresh();
    if (result?.checked) setLastRefresh(outcome(result).text);
    return result && outcome(result);
  };
  /**
   * Imports `links` in the background: the tab stays usable and shows its progress, and what came
   * in toasts when it ends. False when the import did not run (its error toasted).
   */
  const add = async (links: string[]) => {
    setStarting(true);
    try {
      const result = await run('imports.add', { project, links, notes: true });
      const message = await settle(result);
      if (message) toast(message.text, message.tone);
      return Boolean(result);
    } finally {
      setStarting(false);
    }
  };
  return (
    <div data-testid="import-tab" className="@container w-full">
      <div className="grid items-start gap-7 @4xl:grid-cols-[minmax(0,1fr)_minmax(18rem,27%)] @6xl:gap-12">
        <div className="min-w-0 space-y-8">
          <section aria-label="Add context" className="space-y-3">
            <h3 className="font-semibold text-lg tracking-tight">Add context</h3>
            <Muted>
              An agent writes a linked Obsidian note for each issue or page. Sessions in {project}{' '}
              can find these notes when relevant.
            </Muted>
            <PasteLinkForm acting={acting || importing} onImport={add} />
            {importing && <ImportProgressPanel progress={progress} />}
          </section>
          <section aria-label="Project notes" className="space-y-3">
            <div className="flex items-center justify-between flex-wrap gap-2">
              <h3 className="flex items-center gap-2 font-medium">
                Project notes
                {!!list.data?.items.length && (
                  <span className="text-sm text-muted-foreground">
                    {list.data.items.filter((item) => item.note).length} of {list.data.items.length}{' '}
                    ready
                  </span>
                )}
              </h3>
              <Button
                size="sm"
                variant="ghost"
                aria-label="Refresh changed items"
                disabled={acting || importing || !list.data?.items.length}
                onClick={() =>
                  void act(async () =>
                    settle(
                      await run('imports.refresh', { project, notes: true, changedOnly: true }),
                    ),
                  )
                }
              >
                <RefreshCw aria-hidden />
                Refresh changed items
              </Button>
            </div>
            {lastRefresh && <Muted role="status">{lastRefresh}</Muted>}
            {vault && <SourceReviewNotice project={project} revision={revision} />}
            {list.error && (
              <RetryAlert
                title="Could not read project notes"
                message={list.error.message}
                onRetry={list.refresh}
              />
            )}
            {!list.data && list.busy && <Working>Reading project notes</Working>}
            {list.data && (
              <ImportedItems
                items={list.data?.items ?? []}
                acting={acting || importing}
                onRefresh={(id) =>
                  void act(async () =>
                    settle(await run('imports.refresh', { project, id, notes: true })),
                  )
                }
                onOpen={(item) => void openNote(item.note ?? item.snapshot)}
              />
            )}
          </section>
        </div>
        <section aria-label="Sources" className="min-w-0 space-y-3 @4xl:border-l @4xl:pl-6">
          <h3 className="font-medium">Sources</h3>
          <Muted>Browse and import several items at once.</Muted>
          {sources.error && (
            <RetryAlert
              title="Could not read sources"
              message={sources.error.message}
              onRetry={sources.refresh}
            />
          )}
          <SourceCards sources={sources} acting={acting} onBrowse={setBrowsing} />
        </section>
      </div>
      {browsing && (
        <SourcePickerDialog
          source={browsing.id}
          label={browsing.label}
          project={project}
          importing={importing}
          onImport={add}
          onClose={() => setBrowsing(undefined)}
        />
      )}
    </div>
  );
}
