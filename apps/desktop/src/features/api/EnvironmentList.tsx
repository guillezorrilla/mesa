import type { ApiEnvironment } from '@mesa/core/browser';
import { Copy, Layers, Plus } from 'lucide-react';
import type { ComponentProps } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { MenuRow } from '@/components/controls/MenuRow';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { useKeptEdge } from '@/components/layout/useKeptEdge';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { cn } from '@/lib/utils';
import type { Studio } from './useStudio';

/** The library's environments, held at its foot: they open upwards, as tall as the person sets. */
export function EnvironmentList({
  studio: s,
  environments,
  disclosure,
  create,
  duplicate,
}: {
  studio: Studio;
  environments: ApiEnvironment[];
  disclosure: NonNullable<ComponentProps<typeof FoldGroup>['disclosure']>;
  create: () => void;
  duplicate: (environment: ApiEnvironment) => void;
}) {
  const { width, maxWidth, handle } = useKeptEdge({
    name: 'api-environments-height',
    label: 'Resize environments',
    edge: 'top',
    bounds: { min: 80, initial: 200, max: 800, step: 24 },
    // The filter, some collections and the links below.
    keep: 300,
  });
  return (
    <div
      // Open, it gives way before the collections above do.
      className={cn('relative border-t', !disclosure.open && 'shrink-0')}
      style={disclosure.open ? { height: width, maxHeight: maxWidth, minHeight: 80 } : undefined}
    >
      {disclosure.open && <ResizeHandle {...handle} />}
      <div className="h-full overflow-auto px-2 pb-2">
        <FoldGroup
          className="px-1 [&>div:first-child]:sticky [&>div:first-child]:top-0 [&>div:first-child]:z-[1] [&>div:first-child]:bg-panel [&>div:first-child]:pt-2"
          name="Environments"
          disclosure={disclosure}
          action={
            <IconButton label="New environment" icon={Plus} size="icon-xs" onClick={create} />
          }
        >
          {environments.map((e) => (
            <div key={e.id} className="flex items-center">
              <MenuRow
                className="min-w-0 flex-1 gap-2 text-[13px] aria-current:bg-picked"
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
    </div>
  );
}
