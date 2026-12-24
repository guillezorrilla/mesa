import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import type { ITerminalOptions } from '@xterm/xterm';
import { useRef } from 'react';
import { SearchFlags } from '@/components/controls/SearchFlags';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { FindBar } from './FindBar';
import { type Shown, useTerminalFind } from './useTerminalFind';

/** Over a terminal while something is looked for in it: all it has shown, and the find bar. */
export function TerminalFind(props: {
  shown: Shown;
  look: ITerminalOptions;
  light: boolean;
  background: string;
  onClose: () => void;
}) {
  const find = useTerminalFind(props);
  const field = useRef<HTMLInputElement>(null);
  return (
    <div
      data-testid="terminal-find"
      className="absolute inset-0 z-10"
      style={{ background: props.background }}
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
      <div ref={find.host} className="h-full overflow-hidden p-1" />
      <FindBar
        inputRef={field}
        query={find.query}
        onQuery={find.setQuery}
        flags={<SearchFlags value={find.flags} onChange={find.setFlag} />}
        invalid={find.invalid}
        position={find.position}
        onNext={find.next}
        onPrevious={find.previous}
        onClose={props.onClose}
      />
    </div>
  );
}
