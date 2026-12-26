import { type RefObject, useEffect } from 'react';

/** Scrolls the tab selected in `list` into sight whenever `selected` names another. */
export function useSelectedInView(list: RefObject<HTMLElement | null>, selected?: string) {
  useEffect(() => {
    if (selected)
      list.current
        ?.querySelector('[aria-selected=true]')
        ?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  }, [list, selected]);
}
