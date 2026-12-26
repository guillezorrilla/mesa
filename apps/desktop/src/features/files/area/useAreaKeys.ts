import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { type RefObject, useEffect, useEffectEvent } from 'react';
import { pressed } from '@/lib/keyboard/shortcutKeys';

/**
 * The area's keys: save, close, the tab shown before, wrapping, and a Markdown file's next view and
 * its find. They act while the keyboard is
 * in the area, or anywhere for one that is the whole screen (`always`), unless a dialog is open.
 */
export function useAreaKeys(props: {
  area: RefObject<HTMLElement | null>;
  always?: boolean;
  onSave: () => void;
  onClose: () => void;
  onPrevious: () => void;
  onWrap: () => void;
  onNextView?: () => void;
  /** Only with the keyboard in the area: around it, the same key filters the files. */
  onFind?: () => void;
}) {
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const held = document.activeElement;
    const inside = props.area.current?.contains(held);
    const free = props.always && !held?.closest('[role=dialog]');
    if (!inside && !free) return;
    // Alt changes what Z types, so its place on the keyboard says it.
    const wrap = event.code === 'KeyZ' && event.altKey && !event.metaKey && !event.ctrlKey;
    const previous = event.key === 'Tab' && event.ctrlKey && !event.metaKey;
    const act = pressed(event, FIXED_SHORTCUTS.saveFile)
      ? props.onSave
      : pressed(event, FIXED_SHORTCUTS.closeTab)
        ? props.onClose
        : previous
          ? props.onPrevious
          : wrap && !event.shiftKey
            ? props.onWrap
            : pressed(event, FIXED_SHORTCUTS.nextView)
              ? props.onNextView
              : inside && pressed(event, FIXED_SHORTCUTS.findInText)
                ? props.onFind
                : undefined;
    if (!act) return;
    event.preventDefault();
    event.stopPropagation();
    if (!event.repeat) act();
  });
  useEffect(() => {
    // Before the editor, which would type what Alt Z makes.
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen, { capture: true });
    return () => window.removeEventListener('keydown', listen, { capture: true });
  }, []);
}
