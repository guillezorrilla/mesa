import { useSyncExternalStore } from 'react';

/** Set on the body while a dialog or a menu is over the whole app (react-remove-scroll, in Radix). */
const LOCK = 'data-scroll-locked';

const subscribe = (changed: () => void) => {
  const observer = new MutationObserver(changed);
  observer.observe(document.body, { attributeFilter: [LOCK] });
  return () => observer.disconnect();
};

/** Whether a dialog or a menu is over the whole app. */
export const useModalOpen = () =>
  useSyncExternalStore(subscribe, () => document.body.hasAttribute(LOCK));
