import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { Kbd } from '@/components/text/Kbd';
import { DropdownMenuItem } from '@/components/ui/dropdown-menu';
import type { useTerminalActions } from './useTerminalActions';

/** What a right-click in a terminal offers. */
export function TerminalMenuItems(props: {
  /** What is selected in the terminal itself, if anything. */
  selected?: string;
  actions: ReturnType<typeof useTerminalActions>;
  onFind: () => void;
}) {
  const { selected, actions } = props;
  return (
    <>
      {selected && (
        <DropdownMenuItem onSelect={() => void actions.copy(selected, 'the selection')}>
          Copy selection
        </DropdownMenuItem>
      )}
      <DropdownMenuItem onSelect={() => void actions.copyLast()}>Copy last output</DropdownMenuItem>
      <DropdownMenuItem onSelect={props.onFind}>
        Find
        <span className="ml-auto pl-6">
          <Kbd shortcut={FIXED_SHORTCUTS.findInTerminal} />
        </span>
      </DropdownMenuItem>
    </>
  );
}
