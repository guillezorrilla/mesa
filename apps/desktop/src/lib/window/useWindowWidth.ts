import { useSyncExternalStore } from 'react';

const onResize = (changed: () => void) => {
  window.addEventListener('resize', changed);
  return () => window.removeEventListener('resize', changed);
};

/** The window's width in pixels, kept current. */
export const useWindowWidth = () => useSyncExternalStore(onResize, () => window.innerWidth);
