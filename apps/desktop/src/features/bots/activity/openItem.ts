import { createContext, use } from 'react';

/**
 * Opens a bot's item, by its id, in the panel beside its chat; none where there is no panel. `among`
 * is the list it is opened from, in its order, which Previous and Next go through.
 */
export type OpenItem = (id: string, among?: readonly string[]) => void;
export const OpenItemContext = createContext<OpenItem | undefined>(undefined);
export const useOpenItem = () => use(OpenItemContext);

/** The ids of the items a list shows, in its order, for the rows in it that open one. */
export const ItemOrderContext = createContext<readonly string[]>([]);
export const useItemOrder = () => use(ItemOrderContext);
