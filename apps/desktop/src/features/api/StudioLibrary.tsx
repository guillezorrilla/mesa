import { Boxes, Layers, Plus } from 'lucide-react';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { useFilteredGroups } from '@/components/lists/useFilteredGroups';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { LocalAutomation } from './automation/LocalAutomation';
import { clients, ProtocolField } from './protocol/ProtocolField';
import { RequestTree } from './RequestTree';
import type { NewKind, Studio } from './useStudio';

export function StudioLibrary({
  studio: s,
  create,
}: {
  studio: Studio;
  create: (kind: NewKind) => void;
}) {
  const [filter, change] = useState('');
  const query = filter.trim().toLowerCase();
  const { disclosure } = useFilteredGroups(query);
  const filtering = query !== '';
  const match = (text: string) => text.toLowerCase().includes(query);
  const row = 'w-full justify-start gap-2 aria-current:bg-picked';
  return (
    <aside className="w-60 shrink-0 space-y-4 overflow-auto border-r bg-panel p-3 text-[13px]">
      <FilterField
        label="Filter library"
        value={filter}
        onChange={change}
        placeholder="Filter library"
      />
      <FoldGroup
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
          const list = c.requests.filter(
            (r) =>
              match(c.name) ||
              match([r.client?.kind ?? r.method, r.folder, r.name, r.url].join(' ')),
          );
          return (
            <div key={c.id} hidden={!list.length && !match(c.name)}>
              <Button
                variant="ghost"
                size="sm"
                className={row}
                aria-current={s.collection === c && !s.request}
                onClick={() => s.select(c.id)}
              >
                <Boxes />
                <span className="truncate">{c.name}</span>
              </Button>
              {(s.collection === c || filtering) && (
                <div className="ml-4 border-l pl-1">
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
            <Button
              key={e.id}
              size="sm"
              variant="ghost"
              className={row}
              aria-current={s.environment === e}
              onClick={() => s.select(e.id)}
            >
              <Layers />
              <span className="truncate">{e.name}</span>
              {s.activeEnv === e.id && (
                <span className="ml-auto text-state-idle text-xs">Active</span>
              )}
            </Button>
          ))}
      </FoldGroup>
      <LocalAutomation />
    </aside>
  );
}

export function NewDialog({
  studio: s,
  kind,
  folder,
  duplicate,
  close,
}: {
  studio: Studio;
  kind: NewKind;
  folder?: string;
  duplicate?: boolean;
  close: () => void;
}) {
  const [name, setName] = useState(duplicate ? `${s.environment?.name} copy` : '');
  const [protocol, setProtocol] = useState('HTTP');
  const [path, setPath] = useState(folder ?? '');
  const title = (duplicate ? 'Duplicate ' : 'New ') + kind;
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
          : `Add to ${kind === 'request' ? s.collection?.name : s.workspace.name}.`
      }
      onCancel={close}
      submit={{
        testId: 'api-create',
        label: duplicate ? 'Duplicate' : 'Create',
        disabled: !name.trim() || exists,
      }}
      error={exists ? 'Choose a different name.' : undefined}
      onSubmit={() => {
        s.create(
          kind,
          name.trim(),
          path.trim(),
          duplicate ? s.environment?.variables : [],
          clients[protocol],
        );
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
