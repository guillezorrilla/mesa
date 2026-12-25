import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { useKeptWidth, type WidthBounds } from '@/lib/window/useKeptWidth';
import { ResizeHandle } from './ResizeHandle';

const SIDE = {
  left: { edge: 'right', beside: 'border-r', over: 'left-0' },
  right: { edge: 'left', beside: 'border-l', over: 'right-0' },
} as const;

/**
 * A column at a `side` of what it goes with: resizable, its width kept under `name`, and leaving
 * that at least `keep` pixels; `over`: laid over it, where there is no room beside.
 */
export function KeptColumn(props: {
  side: keyof typeof SIDE;
  name: string;
  /** Names its resizable edge. */
  label: string;
  bounds: WidthBounds;
  keep: number;
  over?: boolean;
  children: ReactNode;
}) {
  const { bounds, keep, over } = props;
  const [width, setWidth] = useKeptWidth(props.name, bounds);
  const side = SIDE[props.side];
  return (
    <div
      className={cn(
        'flex min-h-0 flex-col bg-card',
        side.beside,
        over ? cn('absolute inset-y-0 z-20 shadow-lg', side.over) : 'relative',
      )}
      // The cap holds when the room shrinks after a drag (a narrower panel). Beside a third column,
      // both give way down to their least.
      style={
        over
          ? { width: '85%', maxWidth: bounds.max }
          : { width, minWidth: bounds.min, maxWidth: `calc(100% - ${keep}px)` }
      }
    >
      {props.children}
      {!over && (
        <ResizeHandle
          label={props.label}
          edge={side.edge}
          width={width}
          bounds={bounds}
          keep={keep}
          onWidth={setWidth}
        />
      )}
    </div>
  );
}
