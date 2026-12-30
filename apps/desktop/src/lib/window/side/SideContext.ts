import { createContext, use } from 'react';

/** Where a part of the app that can have a window of its own is drawn now. */
export type SidePlace = {
  /** Its own window; undefined in the app's. */
  window?: Window;
  /** Where its dialogs and menus go: it moves with the part, so an open one stays open. */
  layer: HTMLElement;
};

export const SideContext = createContext<SidePlace | undefined>(undefined);

/** Undefined outside such a part. */
export const useSidePlace = () => use(SideContext);
/** The window this part is drawn in: an observer hears only the one it was made in. */
export const useOwnWindow = () => useSidePlace()?.window?.document.defaultView ?? window;
/** The container of a Radix portal: the body unless the part has a layer. */
export const useLayer = () => useSidePlace()?.layer;
