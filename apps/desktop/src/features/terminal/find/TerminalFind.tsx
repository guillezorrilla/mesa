import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import type { ITerminalOptions } from '@xterm/xterm';
import { useRef } from 'react';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { FindBar } from './FindBar';
import { type Shown, useTerminalFind } from './useTerminalFind';

/** Over a terminal while something is looked for in it: all it has shown, and the find bar. */
export function TerminalFind(props: { shown: Shown; look: ITerminalOptions; onClose: () => void }) {
  const { host, ...find } = useTerminalFind(props);
  const field = useRef<HTMLInputElement>(null);
  return (
    <div
      data-testid="terminal-find"
      className="absolute inset-0 z-10"
      style={{ background: props.look.theme?.background }}
      // Captured, as xterm keeps the keys pressed in it.
      onKeyDownCapture={(event) => {
        const again = pressed(event, FIXED_SHORTCUTS.findInTerminal);
        if (!again && event.key !== 'Escape') return;
        event.preventDefault();
        event.stopPropagation();
        if (again) field.current?.select();
        else props.onClose();
      }}
    >
      <div ref={host} className="h-full overflow-hidden p-1" />
      <FindBar inputRef={field} find={find} onClose={props.onClose} />
    </div>
  );
}
