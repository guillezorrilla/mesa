import type { ProjectRow, TreeRow } from '@mesa/core';
import type { ApiAskKind, ApiEnvironment, ApiLibrary, ApiRequest } from '@mesa/core/browser';
import { Boxes, ChevronRight } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { ErrorLine } from '@/components/status/ErrorLine';
import { RetryState } from '@/components/status/RetryState';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { useElementWidth } from '@/lib/window/useElementSize';
import { AskDialog } from './AskDialog';
import { useThreads } from './ask/threads';
import type { OpenEvidence } from './ask/useEvidence';
import { BackendDraftPanel } from './backend/BackendDraftPanel';
import { useBackendDraft } from './backend/useBackendDraft';
import { CollectionPanel } from './CollectionPanel';
import { ContractDialog } from './contract/ContractDialog';
import { BreadcrumbField } from './editor/BreadcrumbField';
import { PairTable } from './editor/PairTable';
import { RequestPanel } from './editor/RequestPanel';
import { useTypedStore } from './editor/send/useTypedStore';
import { ImportDialog, type SharedRequest } from './ImportDialog';
import { ImportReceipt } from './import/ImportReceipt';
import { type LocalDialog, LocalDialogs } from './local/LocalDialogs';
import { NewDialog } from './NewDialog';
import { ProtocolPanel } from './protocol/ProtocolPanel';
import { StudioHeader, StudioTabs } from './StudioHeader';
import { StudioLibrary } from './StudioLibrary';
import type { SessionDraft } from './sessionDraft';
import { RequestShareActions } from './sharing/RequestShareActions';
import { SharingDialog } from './sharing/SharingDialog';
import { type NewKind, useStudio } from './useStudio';
import type { StudioWindow } from './window/useStudioWindow';
import { useKeptNavigation } from './workspaces/useKeptNavigation';

type Props = {
  /** Its own window; without one it offers none. */
  studioWindow?: StudioWindow;
  onDirtyChange?: (dirty: boolean) => void;
  draft?: SessionDraft;
  sharedRequest?: SharedRequest;
  clearDraft?: () => void;
  projects: ProjectRow[];
  /** The board's sessions, for the state and answers of those asked from here. */
  sessions: readonly TreeRow[];
  onSession: (id: string) => void;
  onFile: OpenEvidence;
};
export function ApiStudioScreen(props: Props) {
  const read = useCommand('api.list');
  const navigation = useKeptNavigation();
  if (!read.data || !navigation.ready)
    return read.error ? (
      <RetryState message={read.error.message} onRetry={read.refresh} />
    ) : (
      <CenteredState message="Loading API Studio..." />
    );
  return <Workbench {...props} initial={read.data} navigation={navigation} />;
}

type Dialog =
  | 'import'
  | 'contract'
  | 'sharing'
  | 'ask'
  | 'reload'
  | LocalDialog
  | { kind: NewKind; folder?: string; copy?: ApiEnvironment };
function Workbench({
  initial,
  navigation,
  studioWindow,
  onDirtyChange,
  projects,
  sessions,
  onSession,
  onFile,
  draft,
  sharedRequest,
  clearDraft,
}: Props & { initial: ApiLibrary; navigation: ReturnType<typeof useKeptNavigation> }) {
  const [dialog, setDialog] = useState<Dialog>();
  const s = useStudio(
    initial,
    !!draft ||
      !!sharedRequest ||
      dialog === 'import' ||
      dialog === 'contract' ||
      dialog === 'sharing' ||
      (typeof dialog === 'object' && !!dialog.copy),
    navigation,
  );
  // A hidden KeptScreen stops effects but retains its draft. Leave the guard armed.
  useLayoutEffect(() => {
    onDirtyChange?.(s.dirty);
  }, [s.dirty, onDirtyChange]);
  const { workspace, collection, request, environment } = s;
  const typedStore = useTypedStore(workspace.id);
  const following: typeof s = {
    ...s,
    edit: (item, moved) => {
      if (moved) typedStore.follow(moved.from, moved.to);
      s.edit(item, moved);
    },
  };
  const backend = useBackendDraft(following, draft, clearDraft);
  const investigationResponse = s.last?.response ?? s.last?.partial;
  const screen = useRef<HTMLDivElement>(null);
  const width = useElementWidth(screen, 1200);
  const [libraryOverride, setLibraryOverride] = useState<boolean>();
  const [askLibrary, setAskLibrary] = useState(false);
  const asking = dialog === 'ask';
  const panel = asking ? askLibrary : (libraryOverride ?? width >= 820);
  const { machine } = usePlace();
  const threads = useThreads(
    [workspace.id, s.source?.project, s.source?.checkout, request?.id],
    [s.activeEnv, s.last?.id],
  );
  const editRequest = (next: ApiRequest) => {
    s.exchanges.trackEdit(next);
    s.change(next);
  };
  const ask = (kind: ApiAskKind) => {
    threads.change(() => ({ kind }));
    setDialog('ask');
  };
  const close = () => setDialog(undefined);
  const focusNew = useRef(false);
  useLayoutEffect(() => {
    if (!request?.id || !focusNew.current) return;
    focusNew.current = false;
    screen.current?.querySelector<HTMLInputElement>('[data-request-url]')?.focus();
  }, [request?.id]);
  const create = (kind: NewKind, folder?: string) => {
    if (kind !== 'request') return setDialog({ kind });
    focusNew.current = true;
    s.create('request', '', folder);
  };
  const duplicate = (copy: ApiEnvironment) => setDialog({ kind: 'environment', copy });
  return (
    <div
      ref={screen}
      data-api-studio=""
      data-asking={asking || undefined}
      inert={s.pending}
      className="@container/studio flex h-full min-w-0 flex-col overflow-hidden bg-background text-sm"
    >
      <StudioHeader
        studio={s}
        machine={machine}
        setDialog={setDialog}
        create={create}
        newProtocol={() => setDialog({ kind: 'request' })}
        ask={() => setDialog('ask')}
        studioWindow={studioWindow}
      />
      {s.importReport && (
        <ImportReceipt
          workspaceCount={s.importWorkspaceCount}
          pending={s.pending}
          report={s.importReport}
          undo={s.undoImport}
        />
      )}
      <ErrorLine className="px-4 py-2">
        {s.saveWithoutUndo ? (
          <>
            {s.error}{' '}
            <Button size="sm" variant="outline" onClick={s.saveWithoutUndo}>
              Save all without import undo
            </Button>
          </>
        ) : (
          s.error
        )}
      </ErrorLine>
      <div data-work="" className="flex min-h-0 flex-1">
        {/* The runner dialog must survive responsive sidebar changes. */}
        <StudioLibrary
          key={workspace.id}
          studio={s}
          create={create}
          duplicate={duplicate}
          openSpecs={machine ? undefined : () => setDialog('contract')}
          visible={panel}
        />
        <div className="flex min-w-0 flex-1 flex-col">
          <StudioTabs
            studio={s}
            toggleLibrary={() => (asking ? setAskLibrary(!panel) : setLibraryOverride(!panel))}
            create={create}
          />
          {backend && <BackendDraftPanel draft={backend} onSession={onSession} />}
          {environment ? (
            <section className="space-y-4 overflow-auto p-5">
              <div className="flex items-center gap-2">
                <h2 className="mr-auto font-semibold text-lg">{environment.name}</h2>
                <Button variant="outline" size="sm" onClick={() => duplicate(environment)}>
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
                Enabled values override collection variables. Tokens and other credentials are saved
                encrypted on this Mac and stay out of exports and shares.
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
              <div className="flex min-w-0 items-center gap-1 px-5 py-3">
                <Button
                  size="sm"
                  variant="ghost"
                  className="min-w-0 shrink px-1 text-muted-foreground"
                  title={collection.name}
                  onClick={() => s.select(collection.id)}
                >
                  <Boxes />
                  <span className="truncate">{collection.name}</span>
                </Button>
                <ChevronRight aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
                <BreadcrumbField
                  label="Request folder"
                  placeholder="Folder"
                  value={request.folder}
                  onChange={(folder) => editRequest({ ...request, folder })}
                />
                <ChevronRight aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
                <div className="min-w-0 font-medium">
                  <BreadcrumbField
                    label="Request name"
                    placeholder="Untitled"
                    value={request.name}
                    onChange={(name) => editRequest({ ...request, name })}
                  />
                </div>
                {!request.client && !machine && (
                  <div className="ml-auto flex shrink-0">
                    <RequestShareActions
                      key={request.id}
                      request={request}
                      project={s.source?.project}
                    />
                  </div>
                )}
                {s.source && !backend && (
                  <Button
                    size="sm"
                    variant="ghost"
                    className="min-w-0 shrink"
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
                  typedStore={typedStore}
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
                  onChange={editRequest}
                  busy={s.busy}
                  exchanges={s.exchanges}
                  jar={workspace.id}
                  defaults={workspace.defaults}
                  setDefaults={s.setDefaults}
                  authorization={collection.authorization}
                  typedStore={typedStore}
                  askResponse={ask}
                  source={s.source}
                  onSend={s.send}
                  repository={{
                    projects,
                    request,
                    source: s.source,
                    onFile,
                    question: threads.thread.drafts.tests,
                    disabled: threads.submission.acting,
                    ask: (project, question) => {
                      if (threads.submission.acting) return;
                      threads.change((now) => ({
                        active: undefined,
                        project,
                        location: 'source',
                        kind: 'tests',
                        drafts: { ...now.drafts, tests: question },
                      }));
                      setDialog('ask');
                    },
                  }}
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
              title="Start with a request"
              message="Enter a URL or import a Postman or OpenAPI file."
              action={
                <div className="flex gap-2">
                  <Button onClick={() => create('request')}>New request</Button>
                  <Button variant="outline" onClick={() => setDialog('import')}>
                    Import file
                  </Button>
                </div>
              }
            />
          )}
        </div>
      </div>
      {draft && !draft.backend && (
        <ImportDialog
          key={draft.data.collections[0]?.id}
          revision={s.revision}
          workspace={workspace}
          workspaces={s.workspaces}
          add={(items) => s.migrate(items, draft)}
          close={() => clearDraft?.()}
          draft={draft}
        />
      )}
      {machine === undefined && sharedRequest && !draft && !dialog && (
        <ImportDialog
          initialText={sharedRequest.json}
          revision={s.revision}
          workspace={workspace}
          workspaces={s.workspaces}
          add={s.migrate}
          close={sharedRequest.close}
        />
      )}
      {dialog === 'import' && (
        <ImportDialog
          revision={s.revision}
          workspace={workspace}
          workspaces={s.workspaces}
          add={s.migrate}
          close={close}
        />
      )}
      {!machine && dialog === 'sharing' && (
        <SharingDialog studio={s} restore={() => setDialog('import')} close={close} />
      )}
      {!machine && (dialog === 'mock' || dialog === 'capture' || dialog === 'jar') && (
        <LocalDialogs kind={dialog} workspace={workspace} add={s.add} close={close} />
      )}
      {!machine && dialog === 'contract' && (
        <ContractDialog
          revision={s.revision}
          collection={collection}
          add={s.add}
          edit={s.edit}
          importSpec={() => setDialog('import')}
          close={close}
        />
      )}
      {dialog === 'ask' && (
        <AskDialog
          key={threads.chatKey}
          room={width}
          {...threads}
          source={s.source}
          projects={projects}
          sessions={sessions}
          request={request}
          sent={
            s.exchanges.stale && s.last
              ? {
                  method: s.last.method,
                  route: investigationResponse?.exchange?.route,
                  inputBytes: investigationResponse?.exchange?.inputBytes,
                }
              : undefined
          }
          response={investigationResponse}
          error={s.last?.error}
          onRequest={editRequest}
          onSession={onSession}
          onFile={onFile}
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
