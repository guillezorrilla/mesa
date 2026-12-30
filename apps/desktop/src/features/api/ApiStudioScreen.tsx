import type { ProjectRow } from '@mesa/core';
import type { ApiLibrary } from '@mesa/core/browser';
import {
  Boxes,
  FileDiff,
  FileOutput,
  PanelLeft,
  Plus,
  RefreshCw,
  Save,
  Sparkles,
  Upload,
  X,
} from 'lucide-react';
import { useLayoutEffect, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { ErrorLine } from '@/components/status/ErrorLine';
import { RetryState } from '@/components/status/RetryState';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { useCommand } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { AskDialog } from './AskDialog';
import { CollectionPanel } from './CollectionPanel';
import { ContractDialog } from './contract/ContractDialog';
import { methodColor } from './editor/methodColor';
import { PairTable } from './editor/PairTable';
import { RequestPanel } from './editor/RequestPanel';
import { ImportDialog } from './ImportDialog';
import { ProtocolPanel } from './protocol/ProtocolPanel';
import { NewDialog, StudioLibrary } from './StudioLibrary';
import type { SessionDraft } from './sessionDraft';
import { SharingDialog } from './sharing/SharingDialog';
import { type NewKind, useStudio } from './useStudio';
import { WorkspaceMenu } from './workspaces/WorkspaceMenu';

type Props = {
  onDirtyChange?: (dirty: boolean) => void;
  draft?: SessionDraft;
  clearDraft?: () => void;
  projects: ProjectRow[];
  onSession: (id: string) => void;
};
export function ApiStudioScreen(props: Props) {
  const read = useCommand('api.list');
  if (!read.data)
    return read.error ? (
      <RetryState message={read.error.message} onRetry={read.refresh} />
    ) : (
      <CenteredState message="Loading API Studio..." />
    );
  return <Workbench {...props} initial={read.data} />;
}

type Dialog =
  | 'tests'
  | 'import'
  | 'contract'
  | 'sharing'
  | 'ask'
  | 'reload'
  | { kind: NewKind; folder?: string; duplicate?: boolean };
function Workbench({
  initial,
  onDirtyChange,
  projects,
  onSession,
  draft,
  clearDraft,
}: Props & { initial: ApiLibrary }) {
  const [dialog, setDialog] = useState<Dialog>();
  const s = useStudio(
    initial,
    !!draft || dialog === 'import' || dialog === 'contract' || dialog === 'sharing',
  );
  // A hidden KeptScreen stops effects but retains its draft. Leave the guard armed.
  useLayoutEffect(() => {
    onDirtyChange?.(s.dirty);
  }, [s.dirty, onDirtyChange]);
  const { workspace, collection, request, environment } = s;
  const [panel, setPanel] = useState(true);
  const { machine } = usePlace();
  const close = () => setDialog(undefined);
  const create = (kind: NewKind, folder?: string) => setDialog({ kind, folder });
  return (
    <div
      data-api-studio=""
      inert={s.pending}
      className="flex h-full min-w-0 flex-col overflow-hidden bg-background text-sm"
    >
      <header className="flex shrink-0 items-center gap-2 overflow-x-auto whitespace-nowrap border-b px-4 py-2.5">
        <div className="mr-1 flex items-center gap-2 border-r pr-3">
          <h1 className="font-semibold text-base">API Studio</h1>
          <Badge variant="secondary">Beta</Badge>
        </div>
        <WorkspaceMenu
          workspace={workspace}
          workspaces={s.workspaces}
          dirty={s.workspaceDirty}
          onSelect={s.switchWorkspace}
          onNew={() => create('workspace')}
          onRename={s.rename}
          onDuplicate={s.duplicate}
          onArchive={s.archive}
          onRestore={s.restore}
        />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button size="sm" variant="outline">
              <Plus />
              New
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent>
            {(['request', 'collection', 'environment', 'workspace'] as const).map((kind) => (
              <DropdownMenuItem
                key={kind}
                disabled={kind === 'request' && !collection}
                onSelect={() => create(kind)}
              >
                New {kind}
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
        <Button size="sm" variant="outline" onClick={() => setDialog('import')}>
          <Upload />
          Import
        </Button>
        {!machine && (
          <Button size="sm" variant="outline" onClick={() => setDialog('sharing')}>
            <FileOutput /> Handoff
          </Button>
        )}
        {!machine && (
          <Button size="sm" variant="outline" onClick={() => setDialog('contract')}>
            <FileDiff />
            Contract
          </Button>
        )}
        <span className="ml-auto text-muted-foreground text-xs">{machine ?? 'This Mac'}</span>
        {s.busy && !s.exchanges.sending && (
          <Button
            size="sm"
            variant="outline"
            disabled={s.exchanges.stopping}
            onClick={s.exchanges.cancel}
          >
            Cancel request
          </Button>
        )}
        <IconButton
          label="Reload library"
          icon={RefreshCw}
          disabled={s.busy}
          onClick={() => (s.dirty ? setDialog('reload') : s.reload())}
        />
        <Button
          size="sm"
          variant={s.dirty ? 'default' : 'ghost'}
          disabled={!s.canSave}
          onClick={s.save}
        >
          <Save />
          {s.pending ? 'Working...' : 'Save all'}
        </Button>
        <Button size="sm" variant="secondary" onClick={() => setDialog('ask')}>
          <Sparkles />
          Ask AI
        </Button>
      </header>
      <ErrorLine className="px-4 py-2">{s.error}</ErrorLine>
      <div className="flex min-h-0 flex-1">
        {panel && <StudioLibrary key={workspace.id} studio={s} create={create} />}
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 items-center gap-2 border-b bg-panel px-2 py-1">
            <IconButton icon={PanelLeft} label="Toggle library" onClick={() => setPanel(!panel)} />
            <div className="flex min-w-0 flex-1 gap-1 overflow-x-auto">
              {s.tabs.map((r) => (
                <div
                  key={r.id}
                  aria-current={request === r}
                  className="flex items-center rounded-md aria-current:bg-picked"
                >
                  <Button variant="ghost" size="sm" onClick={() => s.open(r)}>
                    <span className={`font-mono text-xs ${methodColor(r.method)}`}>
                      {r.client?.kind ?? r.method}
                    </span>
                    <span className="max-w-40 truncate">{r.name}</span>
                  </Button>
                  <IconButton
                    icon={X}
                    size="icon-xs"
                    label={`Close ${r.name}`}
                    onClick={() => s.close(r.id)}
                  />
                </div>
              ))}
              {collection && (
                <IconButton icon={Plus} label="Add request" onClick={() => create('request')} />
              )}
            </div>
            <div className="w-44">
              <NativeSelect
                aria-label="Active environment"
                value={s.activeEnv}
                onChange={(e) => s.activate(e.target.value)}
              >
                <option value="">No environment</option>
                {workspace.environments.map((e) => (
                  <option key={e.id} value={e.id}>
                    {e.name}
                  </option>
                ))}
              </NativeSelect>
            </div>
          </div>
          {environment ? (
            <section className="space-y-4 overflow-auto p-5">
              <div className="flex items-center gap-2">
                <h2 className="mr-auto font-semibold text-lg">{environment.name}</h2>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => setDialog({ kind: 'environment', duplicate: true })}
                >
                  Duplicate
                </Button>
                <Button
                  size="sm"
                  disabled={s.activeEnv === environment.id}
                  onClick={() => s.activate(environment.id)}
                >
                  {s.activeEnv === environment.id ? 'Active' : 'Use environment'}
                </Button>
              </div>
              <p className="text-muted-foreground">
                Enabled values override collection variables. Keep credentials out of saved
                definitions.
              </p>
              <PairTable
                key={environment.id}
                maskValues
                rows={environment.variables}
                onChange={s.changeEnv}
              />
            </section>
          ) : request && collection ? (
            <>
              <div className="flex items-center gap-2 overflow-auto px-5 py-3">
                <Button size="sm" variant="ghost" onClick={() => s.select(collection.id)}>
                  <Boxes />
                  {collection.name}
                </Button>
                <span>/</span>
                <Input
                  aria-label="Request folder"
                  placeholder="Folder"
                  className="h-8 max-w-40 border-transparent shadow-none dark:bg-transparent"
                  value={request.folder}
                  onChange={(e) => s.change({ ...request, folder: e.target.value })}
                />
                <span>/</span>
                <Input
                  aria-label="Request name"
                  className="h-8 min-w-28 border-transparent font-medium shadow-none dark:bg-transparent"
                  value={request.name}
                  onChange={(e) => s.change({ ...request, name: e.target.value })}
                />
                {s.source && (
                  <Button
                    size="sm"
                    variant="ghost"
                    title={s.source.file}
                    onClick={() => s.source && onSession(s.source.session)}
                  >
                    Source session
                  </Button>
                )}
              </div>
              {request.client ? (
                <ProtocolPanel
                  key={JSON.stringify([request.id, s.activeEnv])}
                  request={request}
                  client={request.client}
                  collection={collection}
                  variables={s.variables}
                  onChange={s.change}
                />
              ) : (
                <RequestPanel
                  key={request.id}
                  request={request}
                  presets={workspace.presets}
                  savePreset={s.savePreset}
                  removePreset={s.removePreset}
                  variables={s.variables}
                  scope={{
                    collection,
                    environment: s.active,
                    change: (kind, variables) => {
                      if (kind === 'collection') s.edit({ ...collection, variables });
                      else if (s.active) s.editEnvironment({ ...s.active, variables });
                    },
                    jump: (kind) => {
                      if (kind === 'collection') s.select(collection.id, 'variables');
                      else if (s.active) s.select(s.active.id);
                    },
                  }}
                  onChange={s.change}
                  busy={s.busy}
                  exchanges={s.exchanges}
                  defaults={workspace.defaults}
                  setDefaults={s.setDefaults}
                  authorization={collection.authorization}
                  askResponse={() => setDialog('ask')}
                  onSend={s.send}
                  askTests={() => setDialog('tests')}
                  response={s.last?.response}
                  error={s.last?.error}
                />
              )}
            </>
          ) : collection ? (
            <CollectionPanel
              key={collection.id}
              studio={s}
              add={(folder) => create('request', folder)}
            />
          ) : (
            <CenteredState
              icon={Boxes}
              title="Create your first collection"
              message="Start with a blank collection or import a Postman or OpenAPI file."
              action={
                <div className="flex gap-2">
                  <Button onClick={() => create('collection')}>New collection</Button>
                  <Button variant="outline" onClick={() => setDialog('import')}>
                    Import file
                  </Button>
                </div>
              }
            />
          )}
        </div>
      </div>
      {draft && (
        <ImportDialog
          key={draft.data.collections[0]?.id}
          revision={s.revision}
          workspace={workspace}
          add={(items) => s.add(items, draft)}
          close={() => clearDraft?.()}
          draft={draft}
        />
      )}
      {dialog === 'import' && (
        <ImportDialog revision={s.revision} workspace={workspace} add={s.add} close={close} />
      )}
      {!machine && dialog === 'sharing' && (
        <SharingDialog studio={s} restore={() => setDialog('import')} close={close} />
      )}
      {!machine && dialog === 'contract' && (
        <ContractDialog
          revision={s.revision}
          collection={collection}
          add={s.add}
          edit={s.edit}
          close={close}
        />
      )}
      {(dialog === 'ask' || dialog === 'tests') && (
        <AskDialog
          linkedProject={s.source?.project}
          linkedCheckout={s.source?.checkout}
          tests={dialog === 'tests'}
          projects={projects}
          request={request}
          response={s.last?.response}
          onSession={onSession}
          close={close}
        />
      )}
      {dialog === 'reload' && (
        <ActionDialog
          testId="api-reload"
          title="Discard unsaved changes?"
          description="Reloading replaces all workspace drafts with the last saved library and clears responses."
          onCancel={close}
          onSubmit={() => {
            s.reload();
            close();
          }}
          submit={{
            testId: 'api-discard',
            label: 'Discard and reload',
            disabled: false,
            variant: 'destructive',
          }}
        />
      )}
      {typeof dialog === 'object' && <NewDialog {...dialog} studio={s} close={close} />}
    </div>
  );
}
