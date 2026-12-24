import type { ReactNode } from 'react';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { cn } from '@/lib/utils';
import { useKeptWidth } from '@/lib/window/useKeptWidth';

/** The file list's width bounds, default, and arrow-key step, in pixels; `wide` starts wider. */
const LIST_WIDTH = { min: 160, max: 720, initial: 224, step: 32 };
const WIDE_LIST_WIDTH = { ...LIST_WIDTH, initial: 288 };
/** The diff keeps this many pixels beside the list. */
const DIFF_MIN = 240;

/** The column left of a diff, for its file list: resizable, its width kept; `over`: laid over the diff. */
export function DiffListColumn(props: { wide?: boolean; over: boolean; children: ReactNode }) {
  const bounds = props.wide ? WIDE_LIST_WIDTH : LIST_WIDTH;
  const [width, setWidth] = useKeptWidth('mesa.diff.list.width', bounds);
  return (
    <div
      className={cn(
        'flex min-h-0 shrink-0 flex-col border-r bg-card',
        props.over ? 'absolute inset-y-0 left-0 z-20 shadow-lg' : 'relative',
      )}
      // The cap holds when the room shrinks after a drag (a narrower panel).
      style={props.over ? { width: '85%' } : { width, maxWidth: `calc(100% - ${DIFF_MIN}px)` }}
    >
      {props.children}
      {!props.over && (
        <ResizeHandle
          label="Resize file list"
          edge="right"
          width={width}
          bounds={bounds}
          keep={DIFF_MIN}
          onWidth={setWidth}
        />
      )}
    </div>
  );
}
