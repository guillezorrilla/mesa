import { useDeliverNotifications } from './useNativeNotifications';

/** This Mac's own notifications, which go on while the window shows a machine. */
export function MacNotifications() {
  useDeliverNotifications();
  return null;
}
