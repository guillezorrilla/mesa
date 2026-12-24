import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useState } from 'react';
import { useShortcutKeys } from '@/lib/keyboard/useShortcutKeys';
import type { FileTarget } from '../tabs/tab';

/** What the palette asks of the files in view: to open one, or without `open` to show Quick Open. */
export type FileRequest = { open?: FileTarget };

/**
 * Whether Quick Open shows over a place, which `has` files: Cmd+P and `show` open it, and so does a
 * new `request`, which may name a file to open instead.
 */
export function useQuickOpen(props: {
  has: boolean;
  request?: FileRequest;
  onOpen: (target: FileTarget) => void;
}) {
  const { has, request } = props;
  const [open, setOpen] = useState(false);
  const [opening, setOpening] = useState<FileTarget>();
  const [answered, setAnswered] = useState(request);
  if (request !== answered) {
    setAnswered(request);
    if (has && request?.open) setOpening(request.open);
    else if (has) setOpen(true);
  }
  const openAsked = useEffectEvent(props.onOpen);
  useEffect(() => {
    if (opening) openAsked(opening);
  }, [opening]);
  const show = () => setOpen(true);
  useShortcutKeys(has ? [[FIXED_SHORTCUTS.goToFile, show]] : []);
  return { open: open && has, show: has ? show : undefined, close: () => setOpen(false) };
}
