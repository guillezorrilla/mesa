import { Boxes, Layers, Plus } from 'lucide-react';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { methodColor } from './editor/methodColor';
import type { NewKind, Studio } from './useStudio';

export function StudioLibrary({
  studio: s,
  create,
}: {
  studio: Studio;
  create: (kind: NewKind) => void;
}) {
  const [query, setQuery] = useState('');
  const match = (text: string) => text.toLowerCase().includes(query.trim().toLowerCase());
  const row = 'w-full justify-start gap-2 aria-current:bg-picked';
  return (
    <aside className="w-60 shrink-0 space-y-4 overflow-auto border-r bg-panel p-3 text-[13px]">
      <FilterField
        label="Filter library"
        value={query}
        onChange={setQuery}
        placeholder="Filter library"
      />
      <FoldGroup
        name="Collections"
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
            (r) => match(c.name) || match([r.method, r.folder, r.name, r.url].join(' ')),
          );
          if (!list.length && !match(c.name)) return null;
          return (
            <div key={c.id}>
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
              {(s.collection === c || query) && (
                <div className="ml-4 border-l pl-1">
                  {list.map((r) => (
                    <Button
                      key={r.id}
                      size="sm"
                      variant="ghost"
                      className={row}
                      aria-current={s.request === r}
                      title={`${r.folder}/${r.name}`}
                      onClick={() => s.open(r)}
                    >
                      <span
                        className={
                          'w-10 shrink-0 truncate text-left font-mono text-[10px] font-semibold ' +
                          methodColor(r.method)
                        }
                      >
                        {r.method}
                      </span>
                      <span className="truncate">{r.name}</span>
                    </Button>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </FoldGroup>
      <FoldGroup
        name="Environments"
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
        s.create(kind, name.trim(), path.trim(), duplicate ? s.environment?.variables : []);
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
