import { createContext, useContext } from 'react';

/** Opens a bot's item, by its id, in the panel beside its chat; none where there is no panel. */
export const OpenItemContext = createContext<((id: string) => void) | undefined>(undefined);
export const useOpenItem = () => useContext(OpenItemContext);
