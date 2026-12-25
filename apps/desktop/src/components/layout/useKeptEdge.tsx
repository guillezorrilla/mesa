import { useKeptWidth, type WidthBounds } from '@/lib/window/useKeptWidth';
import { ResizeHandle } from './ResizeHandle';

/**
 * A panel's width, kept under `name`, and the resizable `handle` to draw in it. `maxWidth` leaves
 * what is beside it at least `keep` pixels when the room shrinks after a drag (a narrower window).
 */
export function useKeptEdge(props: {
  name: string;
  /** Names the handle. */
  label: string;
  edge: 'left' | 'right';
  bounds: WidthBounds;
  keep: number;
}) {
  const { bounds, keep } = props;
  const [width, setWidth] = useKeptWidth(props.name, bounds);
  return {
    width,
    maxWidth: `calc(100% - ${keep}px)`,
    handle: (
      <ResizeHandle
        label={props.label}
        edge={props.edge}
        width={width}
        bounds={bounds}
        keep={keep}
        onWidth={setWidth}
      />
    ),
  };
}
