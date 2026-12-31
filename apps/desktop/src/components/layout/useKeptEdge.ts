import { useKeptWidth, type WidthBounds } from '@/lib/window/useKeptWidth';

/**
 * A panel's width (a `top` edge's height), kept under `name`, and what the ResizeHandle drawn in
 * it takes. `maxWidth` leaves what is beside it at least `keep` pixels when the room shrinks after a
 * drag (a narrower window).
 */
export function useKeptEdge(props: {
  name: string;
  /** Names the handle. */
  label: string;
  edge: 'left' | 'right' | 'top';
  bounds: WidthBounds;
  keep: number;
}) {
  const { name, keep, ...edge } = props;
  const [width, onWidth] = useKeptWidth(name, edge.bounds);
  return {
    width,
    maxWidth: `calc(100% - ${keep}px)`,
    handle: { ...edge, keep, width, onWidth },
  };
}
