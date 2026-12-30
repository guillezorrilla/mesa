import type { ApiWorkspace } from '@mesa/core/browser';
import {
  Archive,
  ArchiveRestore,
  Boxes,
  Check,
  ChevronDown,
  Copy,
  Pencil,
  Plus,
} from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
} from '@/components/ui/command';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { substringFilter } from '@/lib/text/substringFilter';

type Props = {
  workspace: ApiWorkspace;
  workspaces: ApiWorkspace[];
  dirty: boolean;
  onSelect: (id: string) => void;
  onNew: () => void;
  onRename: (name: string) => void;
  onDuplicate: (name: string) => void;
  onArchive: () => void;
  onRestore: (id: string) => void;
};

type Action = 'Rename' | 'Duplicate' | 'Archive';

export function WorkspaceMenu(props: Props) {
  const { workspace, workspaces, dirty } = props;
  const [trigger, setTrigger] = useState<HTMLButtonElement | null>(null);
  const [panel, show] = useState<'menu' | Action>();
  const active = workspaces.filter((w) => !w.archived);
  const archived = workspaces.filter((w) => w.archived);
  const close = () => show(undefined);
  const action = panel === 'menu' ? undefined : panel;
  return (
    <>
      <Popover open={panel === 'menu'} onOpenChange={(open) => show(open ? 'menu' : undefined)}>
        <PopoverTrigger asChild>
          <Button
            ref={setTrigger}
            size="sm"
            variant="ghost"
            aria-label="Workspace"
            aria-description={dirty ? `${workspace.name}, unsaved changes` : workspace.name}
            title={workspace.name}
            className="max-w-52 transition-none focus-visible:ring-2 focus-visible:ring-inset active:bg-accent data-[state=open]:bg-accent"
          >
            <Boxes aria-hidden className="text-muted-foreground" />
            <span className="truncate">{workspace.name}</span>
            {dirty && <span className="text-xs text-state-waiting">Unsaved</span>}
            <ChevronDown aria-hidden className="text-muted-foreground" />
          </Button>
        </PopoverTrigger>
        <PopoverContent
          align="start"
          aria-label="Workspaces"
          className="w-72 p-0"
          onCloseAutoFocus={(event) => {
            if (action) event.preventDefault();
          }}
        >
          <Command
            label="Workspaces"
            defaultValue={`switch ${workspace.id}`}
            filter={(value, search, keywords) => substringFilter(keywords?.[0] ?? value, search)}
            loop
          >
            <CommandInput placeholder="Search workspaces" />
            <CommandList className="max-h-[min(24rem,calc(var(--radix-popover-content-available-height)-2.5rem))]">
              <CommandEmpty>No matching workspaces.</CommandEmpty>
              <CommandGroup heading="Switch workspace">
                {active.map((w) => (
                  <CommandItem
                    key={w.id}
                    value={`switch ${w.id}`}
                    keywords={[w.name]}
                    title={w.name}
                    aria-current={w.id === workspace.id}
                    onSelect={() => {
                      close();
                      if (w.id !== workspace.id) props.onSelect(w.id);
                    }}
                  >
                    <span className="truncate">{w.name}</span>
                    {w.id === workspace.id && <Check aria-hidden className="ml-auto" />}
                  </CommandItem>
                ))}
              </CommandGroup>
              <CommandSeparator />
              <CommandGroup>
                <CommandItem
                  onSelect={() => {
                    close();
                    props.onNew();
                  }}
                >
                  <Plus aria-hidden /> New workspace
                </CommandItem>
                <CommandItem onSelect={() => show('Rename')}>
                  <Pencil aria-hidden /> Rename workspace
                </CommandItem>
                <CommandItem onSelect={() => show('Duplicate')}>
                  <Copy aria-hidden /> Duplicate workspace
                </CommandItem>
                <CommandItem
                  disabled={active.length < 2}
                  title={active.length < 2 ? 'Keep one workspace active' : undefined}
                  onSelect={() => show('Archive')}
                >
                  <Archive aria-hidden /> Archive workspace
                </CommandItem>
              </CommandGroup>
              {archived.length > 0 && (
                <CommandGroup heading="Archived">
                  {archived.map((w) => (
                    <CommandItem
                      key={w.id}
                      value={`restore ${w.id}`}
                      keywords={[`Restore ${w.name}`]}
                      title={w.name}
                      onSelect={() => {
                        close();
                        props.onRestore(w.id);
                      }}
                    >
                      <ArchiveRestore aria-hidden />
                      <span className="truncate">Restore {w.name}</span>
                    </CommandItem>
                  ))}
                </CommandGroup>
              )}
            </CommandList>
          </Command>
        </PopoverContent>
      </Popover>
      {action && <WorkspaceDialog {...props} action={action} close={close} trigger={trigger} />}
    </>
  );
}

function WorkspaceDialog({
  workspace,
  workspaces,
  action,
  close,
  trigger,
  onRename,
  onDuplicate,
  onArchive,
}: Props & {
  action: Action;
  close: () => void;
  trigger: HTMLButtonElement | null;
}) {
  const archive = action === 'Archive';
  const duplicate = action === 'Duplicate';
  const [draft, edit] = useState(duplicate ? `${workspace.name} copy` : workspace.name);
  const name = draft.trim();
  const unchanged = !duplicate && name === workspace.name;
  const exists = !unchanged && workspaces.some((w) => w.name.trim() === name);
  const disabled = archive
    ? !workspaces.some((w) => !w.archived && w.id !== workspace.id)
    : !name || unchanged || exists;
  return (
    <ActionDialog
      title={`${action} workspace`}
      description={
        archive
          ? `Move "${workspace.name}" to Archived with its drafts. You can restore it from the workspace menu.`
          : duplicate
            ? 'Copy collections, requests and environments into a separate workspace.'
            : 'Update the name shown in API Studio.'
      }
      note="Use Save all to keep the change."
      testId="api-workspace"
      returnFocus={trigger}
      error={exists ? 'That name is already in use. Choose another.' : undefined}
      onCancel={close}
      submit={{ label: action, testId: 'api-workspace-submit', disabled }}
      onSubmit={() => {
        if (disabled) return;
        if (archive) onArchive();
        else if (duplicate) onDuplicate(name);
        else onRename(name);
        close();
      }}
    >
      {!archive && (
        <Label className="grid gap-2">
          Workspace name
          <Input
            aria-label="Workspace name"
            aria-invalid={exists}
            value={draft}
            onChange={(event) => edit(event.target.value)}
          />
        </Label>
      )}
    </ActionDialog>
  );
}
