import { cellUnder, type TerminalView } from './terminalWheel';

/** Where the pointer was, in CSS pixels of the window. */
export type Point = { x: number; y: number };

/** The SGR reports of a right-click at a cell. */
const clickReports = (col: number, row: number) => `\x1b[<2;${col};${row}M\x1b[<2;${col};${row}m`;

/**
 * Takes the right-clicks in `el` before xterm reports them to tmux, whose own menu they would open:
 * each opens ours, unless a full-screen program has the mouse (`taken`), which then gets it.
 * Returns what stops it.
 */
export function takeRightClicks(
  el: HTMLElement,
  deps: {
    view: () => TerminalView;
    send: (reports: string) => void;
    taken: () => Promise<boolean>;
    onMenu: (at: Point) => void;
  },
) {
  const press = (event: MouseEvent) => {
    if (event.button === 2 || (event.button === 0 && event.ctrlKey)) event.stopPropagation();
  };
  const click = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
    const view = deps.view();
    const { col, row } = cellUnder(view, event);
    const at = { x: event.clientX, y: event.clientY };
    void deps.taken().then((taken) => {
      if (!taken) deps.onMenu(at);
      else if (view.mouse) deps.send(clickReports(col, row));
    });
  };
  el.addEventListener('mousedown', press, true);
  el.addEventListener('contextmenu', click, true);
  return () => {
    el.removeEventListener('mousedown', press, true);
    el.removeEventListener('contextmenu', click, true);
  };
}
