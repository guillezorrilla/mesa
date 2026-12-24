import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Kbd } from '@/components/text/Kbd';
import { Muted } from '@/components/text/Muted';
import { Command, CommandInput, CommandItem, CommandList } from '@/components/ui/command';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { FoundFileLabel } from './FoundFileLabel';
import { type QuickOpenProps, useQuickOpenList } from './useQuickOpenList';

/**
 * Quick Open: a few letters of a file's name, and Enter opens the best match. Nothing typed lists
 * the files opened last, and `name:42` goes to a line.
 */
export function QuickOpen(props: QuickOpenProps) {
  const list = useQuickOpenList(props);
  const { hits } = list;
  return (
    <Dialog open onOpenChange={(open) => !open && props.onClose()}>
      <DialogContent
        data-testid="quick-open"
        showCloseButton={false}
        aria-describedby={undefined}
        className="top-[12%] flex max-h-[min(64vh,520px)] translate-y-0 flex-col gap-0 overflow-hidden p-0 sm:max-w-[620px]"
        onCloseAutoFocus={list.onCloseAutoFocus}
      >
        <DialogTitle className="sr-only">Go to file</DialogTitle>
        <Command
          shouldFilter={false}
          value={list.selected}
          onValueChange={list.select}
          className="min-h-0 flex-1 bg-background"
        >
          <div className="flex items-center border-b pr-3 [&_[data-slot=command-input-wrapper]]:h-11 [&_[data-slot=command-input-wrapper]]:flex-1 [&_[data-slot=command-input-wrapper]]:border-0">
            <CommandInput
              autoFocus
              aria-label="Go to file"
              placeholder="Go to file"
              value={list.query}
              onValueChange={list.setQuery}
              onKeyDown={list.onKeyDown}
            />
            <Kbd>esc</Kbd>
          </div>
          <CommandList className="max-h-none min-h-0 flex-1 p-1.5" aria-label="Files">
            {hits.map((hit) => (
              <CommandItem
                key={hit.path}
                value={hit.path}
                title={hit.path}
                data-testid="quick-open-file"
                onSelect={() => list.open(hit)}
              >
                <FoundFileLabel file={hit} />
              </CommandItem>
            ))}
            <ErrorLine className="p-3">{list.error?.message}</ErrorLine>
            {!hits.length && !list.error && list.settled && (
              <Muted className="p-4 text-center">
                {list.query.trim() ? 'No file fits that.' : 'No files here yet.'}
              </Muted>
            )}
          </CommandList>
          <div className="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1 border-t px-3 py-2 text-xs text-muted-foreground">
            <span className="flex items-center gap-1.5">
              <Kbd>↵</Kbd> open
            </span>
            {list.other && (
              <span className="flex items-center gap-1.5">
                <Kbd shortcut={FIXED_SHORTCUTS.openOther} /> open in {list.other}
              </span>
            )}
            <span className="ml-auto">Add :42 to go to a line</span>
          </div>
        </Command>
      </DialogContent>
    </Dialog>
  );
}
