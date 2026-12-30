import { useSyncExternalStore } from 'react';

/** Set on the body while a dialog or a menu is over the whole app (react-remove-scroll, in Radix). */
const LOCK = 'data-scroll-locked';

const subscribe = (changed: () => void) => {
  const observer = new MutationObserver(changed);
  observer.observe(document.body, { attributeFilter: [LOCK] });
  return () => observer.disconnect();
};

/** What an open one is drawn as: the lock is there for one in a window beside this too. */
const MODAL = '[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]';
export const hasModal = () => !!document.querySelector(MODAL);

/** Whether a dialog or a menu is over the whole app. */
export const useModalOpen = () =>
  useSyncExternalStore(subscribe, () => document.body.hasAttribute(LOCK) && hasModal());
