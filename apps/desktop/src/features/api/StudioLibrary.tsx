import type { ApiEnvironment } from '@mesa/core/browser';
import { BookOpen, Boxes, ChevronDown, ChevronRight, GitBranch, History, Plus } from 'lucide-react';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { MenuRow } from '@/components/controls/MenuRow';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { useKeptEdge } from '@/components/layout/useKeptEdge';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { useFilteredGroups } from '@/components/lists/useFilteredGroups';
import { LocalAutomation } from './automation/LocalAutomation';
import { EnvironmentList } from './EnvironmentList';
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
  const { width, maxWidth, handle } = useKeptEdge({
    name: 'api-library-width',
    label: 'Resize library',
    edge: 'right',
    bounds: { min: 200, initial: 248, max: 560, step: 16 },
    keep: 360,
  });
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
      className="relative flex shrink-0 flex-col border-r bg-panel text-[13px]"
      style={{ width, minWidth: `min(${handle.bounds.min}px, 70%)`, maxWidth }}
    >
      <ResizeHandle {...handle} />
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
        <div className="min-h-24 flex-[1_0_0] space-y-3 overflow-auto px-2 pb-2">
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
        </div>
      )}
      {visible && !history && (
        <EnvironmentList
          studio={s}
          environments={s.workspace.environments.filter((e) => match(e.name))}
          disclosure={disclosure('environments')}
          create={() => create('environment')}
          duplicate={duplicate}
        />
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
