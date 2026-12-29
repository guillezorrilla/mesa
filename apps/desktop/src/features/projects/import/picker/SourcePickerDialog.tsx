import type { SourceId } from '@mesa/core';
import { NOTES_MAX_ITEMS } from '@mesa/core/browser';
import { Search } from 'lucide-react';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { useTypedGuard } from '@/lib/window/useTypedGuard';
import { IncludeDescendantsDialog } from '../IncludeDescendantsDialog';
import { SourceTreeChildren } from './SourceTreeChildren';
import { usePicked } from './usePicked';

/** Import selected sources as project notes, with progress shown on the Context tab. */
export function SourcePickerDialog(props: {
  source: SourceId;
  label: string;
  project: string;
  /** An import into the project is running. */
  importing: boolean;
  onImport: (links: string[]) => void;
  onClose: () => void;
}) {
  const picker = usePicked(props.source);
  const [query, setQuery] = useState('');
  const [search, setSearch] = useState('');
  const count = picker.picked.size;
  // Core refuses this too; said here, before Import, so a big tick is not lost to it.
  const tooMany = count > NOTES_MAX_ITEMS;
  const links = [...picker.picked.values()].map((item) => item.url);
  // Only the ticks are lost: what is typed is a search.
  const guard = useTypedGuard(() => count > 0, true);
  const leave = () => guard.leave(props.onClose);
  const submit = () => {
    props.onImport(links);
    props.onClose();
  };
  return (
    <Dialog open onOpenChange={(open) => !open && leave()}>
      <DialogContent
        setup
        data-testid="source-picker-dialog"
        size="large"
        className="flex max-h-[calc(100vh-2rem)] flex-col"
      >
        <DialogHeader>
          <DialogTitle>Browse {props.label}</DialogTitle>
          <DialogDescription>
            An agent writes an Obsidian note for each item you add to {props.project}.
          </DialogDescription>
        </DialogHeader>
        <form
          className="flex items-center gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            setSearch(query.trim());
          }}
        >
          <Input
            aria-label={`Search ${props.label}`}
            placeholder="Search page titles and issue text"
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              if (!event.target.value.trim()) setSearch('');
            }}
          />
          <Button type="submit" variant="secondary" size="icon" aria-label="Search">
            <Search aria-hidden />
          </Button>
        </form>
        <div
          data-testid="source-tree"
          className="min-h-48 flex-1 overflow-y-auto rounded-md border p-1"
        >
          <SourceTreeChildren
            key={search}
            source={props.source}
            {...(search ? { search } : {})}
            depth={0}
            picker={picker}
          />
        </div>
        {tooMany && (
          <ErrorLine data-testid="too-many">
            Select at most {NOTES_MAX_ITEMS} items per import. Add the rest in another batch.
          </ErrorLine>
        )}
        <DialogFooter className="items-center gap-3 sm:justify-between">
          <span data-testid="picked-count" className="text-muted-foreground text-sm">
            {picker.including
              ? 'Ticking the pages under it...'
              : props.importing
                ? `${count} ticked; an import is running`
                : `${count} ticked`}
          </span>
          <div className="flex items-center gap-3">
            <Button variant="outline" onClick={leave}>
              Cancel
            </Button>
            <Button
              data-testid="import-picked"
              disabled={props.importing || picker.including || !count || tooMany}
              onClick={submit}
            >
              Import
            </Button>
          </div>
        </DialogFooter>
        {guard.ask}
        {picker.asking && (
          <IncludeDescendantsDialog
            page={picker.asking}
            onInclude={() => picker.asking && void picker.include(picker.asking)}
            onDismiss={picker.dismiss}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
