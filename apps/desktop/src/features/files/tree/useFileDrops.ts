import { type RefObject, useEffect, useEffectEvent } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';

/** Files dropped from Finder on `box`: hears their paths and the folder of the row under them. */
export function useFileDrops(
  box: RefObject<HTMLElement | null>,
  onDrop: (folder: string, paths: string[]) => void,
) {
  const { fileDrops } = usePlatform();
  const dropped = useEffectEvent(onDrop);
  useEffect(() => {
    let active = true;
    let stop: (() => void) | undefined;
    void fileDrops
      .onDrop(({ paths, x, y }) => {
        const at = document.elementFromPoint(x, y);
        if (!active || !at || !box.current?.contains(at)) return;
        dropped(at.closest<HTMLElement>('[data-folder]')?.dataset.folder ?? '', paths);
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    return () => {
      active = false;
      stop?.();
    };
  }, [fileDrops, box]);
}
