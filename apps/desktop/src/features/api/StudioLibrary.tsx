import type { ApiEnvironment } from '@mesa/core/browser';
import {
  BookOpen,
  Boxes,
  ChevronDown,
  ChevronRight,
  Copy,
  GitBranch,
  History,
  Layers,
  Plus,
} from 'lucide-react';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { MenuRow } from '@/components/controls/MenuRow';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { useFilteredGroups } from '@/components/lists/useFilteredGroups';
import { Input } from '@/components/ui/input';
import { LocalAutomation } from './automation/LocalAutomation';
import { clients, ProtocolField } from './protocol/ProtocolField';
import { RequestTree } from './RequestTree';
import { CollectionRunner } from './runner/CollectionRunDialog';
import { StudioHistory } from './StudioHistory';
import type { NewKind, Studio } from './useStudio';

export function StudioLibrary({
  studio: s,
  create,
  duplicate,
  openSpecs,
  visible,
}: {
  visible: boolean;
  studio: Studio;
  create: (kind: NewKind) => void;
  duplicate: (environment: ApiEnvironment) => void;
  /** None on another machine, whose checkouts are not here to review. */
  openSpecs?: () => void;
}) {
  const [view, setView] = useState('library');
  const [filter, change] = useState('');
  const [historyFilter, search] = useState('');
  const selected = s.collection?.id;
  const [previous, setPrevious] = useState(selected);
  const [expanded, expand] = useState(selected);
  if (previous !== selected) {
    setPrevious(selected);
    expand(selected);
  }
  const history = view === 'history';
  const query = filter.trim().toLowerCase();
  const { disclosure } = useFilteredGroups(query);
  const match = (text: string) => text.toLowerCase().includes(query);
  const row = 'min-w-0 gap-2 text-[13px] aria-current:bg-picked';
  const sources = s.workspace.collections.filter((c) => c.source || c.origin);
  return (
    <aside
      hidden={!visible}
      className="flex w-62 max-w-[70%] @max-[51rem]/studio:w-56 shrink-0 flex-col border-r bg-panel text-[13px]"
    >
      <div className="grid gap-3 p-3">
        <SegmentedControl
          wide
          label="Request navigation"
          value={view}
          onChange={setView}
          options={[
            [
              'library',
              <>
                <Boxes />
                Library
              </>,
            ],
            [
              'history',
              <>
                <History />
                History
              </>,
            ],
          ]}
        />
        <FilterField
          label={history ? 'Filter history' : 'Filter library'}
          value={history ? historyFilter : filter}
          onChange={history ? search : change}
          placeholder={history ? 'Filter history' : 'Filter requests or folders'}
          className="h-8 [&>input]:text-[13px]"
        />
      </div>
      {visible && history && (
        <StudioHistory studio={s} query={historyFilter.trim().toLowerCase()} />
      )}
      {visible && !history && (
        <div className="flex-1 space-y-3 overflow-auto px-2 pb-2">
          <FoldGroup
            className="px-1"
            name="Collections"
            disclosure={disclosure('collections')}
            action={
              <IconButton
                label="New collection"
                icon={Plus}
                size="icon-xs"
                onClick={() => create('collection')}
              />
            }
          >
            {s.workspace.collections.map((c) => {
              const list = match(c.name)
                ? c.requests
                : c.requests.filter((r) =>
                    match([r.client?.kind ?? r.method, r.folder, r.name, r.url].join(' ')),
                  );
              if (!list.length && !match(c.name)) return null;
              const { open, toggle } = query
                ? disclosure(`collection:${c.id}`)
                : {
                    open: expanded === c.id,
                    toggle: () => expand(expanded === c.id ? undefined : c.id),
                  };
              const Chevron = open ? ChevronDown : ChevronRight;
              return (
                <div key={c.id}>
                  <div className="flex items-center">
                    <IconButton
                      icon={Chevron}
                      size="icon-xs"
                      aria-expanded={open}
                      label={`${open ? 'Collapse' : 'Expand'} ${c.name}`}
                      onClick={toggle}
                    />
                    <MenuRow
                      className={`${row} flex-1 font-medium`}
                      aria-current={s.collection === c && !s.request}
                      onClick={() => {
                        if (!open) toggle();
                        s.select(c.id);
                      }}
                    >
                      {c.origin || c.source ? <GitBranch /> : <Boxes />}
                      <span className="truncate">{c.name}</span>
                      {c.origin && <span className="ml-auto text-state-working text-xs">Mesa</span>}
                    </MenuRow>
                  </div>
                  {open && (
                    <div className="ml-2 border-l pl-1">
                      <RequestTree
                        requests={list}
                        selected={s.collection === c ? s.request : undefined}
                        query={query}
                        onOpen={s.open}
                      />
                    </div>
                  )}
                </div>
              );
            })}
          </FoldGroup>
          <FoldGroup
            className="border-t px-1 pt-2"
            name="Environments"
            disclosure={disclosure('environments')}
            action={
              <IconButton
                label="New environment"
                icon={Plus}
                size="icon-xs"
                onClick={() => create('environment')}
              />
            }
          >
            {s.workspace.environments
              .filter((e) => match(e.name))
              .map((e) => (
                <div key={e.id} className="flex items-center">
                  <MenuRow
                    className={`${row} flex-1`}
                    aria-current={s.environment === e}
                    onClick={() => s.select(e.id)}
                  >
                    <Layers />
                    <span className="truncate">{e.name}</span>
                    {s.activeEnv === e.id && (
                      <span className="ml-auto text-state-idle text-xs">Active</span>
                    )}
                  </MenuRow>
                  <IconButton
                    label={`Duplicate ${e.name}`}
                    icon={Copy}
                    size="icon-xs"
                    onClick={() => duplicate(e)}
                  />
                </div>
              ))}
          </FoldGroup>
        </div>
      )}
      <div className="max-h-[35%] overflow-auto border-t p-2 text-muted-foreground empty:hidden [&>div]:border-0 [&>div]:pt-0">
        {sources.map((c) => (
          <MenuRow key={c.id} className={row} title={c.name} onClick={() => s.select(c.id)}>
            <GitBranch />
            <span className="truncate">{sources.length === 1 ? 'From session' : c.name}</span>
            <span className="ml-auto text-state-working text-xs">
              {c.requests.length} {c.requests.length === 1 ? 'request' : 'requests'}
            </span>
          </MenuRow>
        ))}
        {openSpecs && (
          <MenuRow className={row} onClick={openSpecs}>
            <BookOpen />
            API specs
          </MenuRow>
        )}
        {s.request && s.collection && (
          <CollectionRunner
            library
            collection={s.collection}
            environment={s.active}
            disabled={s.busy}
          />
        )}
        <LocalAutomation />
      </div>
    </aside>
  );
}

export function NewDialog({
  studio: s,
  kind,
  folder,
  copy,
  close,
}: {
  studio: Studio;
  kind: NewKind;
  folder?: string;
  copy?: ApiEnvironment;
  close: () => void;
}) {
  const [name, setName] = useState(copy ? `${copy.name} copy` : '');
  const [protocol, setProtocol] = useState('GraphQL');
  const [path, setPath] = useState(folder ?? '');
  const title = kind === 'request' ? 'New protocol request' : (copy ? 'Duplicate ' : 'New ') + kind;
  const list =
    kind === 'workspace'
      ? s.workspaces
      : kind === 'collection'
        ? s.workspace.collections
        : kind === 'environment'
          ? s.workspace.environments
          : [];
  const exists = list.some((item) => item.name === name.trim());
  return (
    <ActionDialog
      testId="api-new"
      title={title}
      description={
        kind === 'workspace'
          ? 'Group related collections and environments.'
          : `Add to ${kind === 'request' ? ((s.collection ?? s.workspace.collections[0])?.name ?? 'My collection') : s.workspace.name}.`
      }
      onCancel={close}
      submit={{
        testId: 'api-create',
        label: copy ? 'Duplicate' : 'Create',
        disabled: !name.trim() || exists,
      }}
      error={exists ? 'Choose a different name.' : undefined}
      onSubmit={() => {
        s.create(kind, name.trim(), path.trim(), copy?.variables, clients[protocol]);
        close();
      }}
    >
      <div className="grid gap-3">
        <Input
          aria-label="Name"
          placeholder="Name"
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        {kind === 'request' && <ProtocolField value={protocol} onChange={setProtocol} />}
        {kind === 'request' && (
          <Input
            aria-label="Folder"
            placeholder="Folder (optional)"
            value={path}
            onChange={(e) => setPath(e.target.value)}
          />
        )}
      </div>
    </ActionDialog>
  );
}
