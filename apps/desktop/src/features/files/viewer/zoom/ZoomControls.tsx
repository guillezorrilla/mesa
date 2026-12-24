import { ZoomIn, ZoomOut } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { STEP, type Zoom } from './useZoom';

/** Smaller, larger, and how large it is, which goes between fitted and its own size. */
export function ZoomControls({ zoom }: { zoom: Zoom }) {
  const { scale, fitting, zoomTo } = zoom;
  const other = fitting ? 'Show at its own size' : 'Fit';
  return (
    <>
      <IconButton label="Zoom out" icon={ZoomOut} onClick={() => zoomTo(scale / STEP)} />
      <Button
        type="button"
        variant="ghost"
        size="sm"
        title={other}
        aria-label={`${Math.round(scale * 100)}%, ${other}`}
        className="w-12 px-0 font-normal text-muted-foreground text-xs tabular-nums"
        onClick={() => zoomTo(fitting ? 1 : undefined)}
      >
        {Math.round(scale * 100)}%
      </Button>
      <IconButton label="Zoom in" icon={ZoomIn} onClick={() => zoomTo(scale * STEP)} />
    </>
  );
}
