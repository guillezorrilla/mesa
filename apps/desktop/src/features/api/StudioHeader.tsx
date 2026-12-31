import {
  AppWindow,
  Cookie,
  Ellipsis,
  FileOutput,
  Layers,
  PanelLeft,
  PanelTopOpen,
  Plus,
  Radio,
  RefreshCw,
  Save,
  Server,
  Sparkles,
  Upload,
} from 'lucide-react';
import { useId, useRef } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { MenuRow } from '@/components/controls/MenuRow';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { NativeSelect } from '@/components/ui/native-select';
import { moveAmong } from '@/lib/keyboard/moveAmong';
import { cn } from '@/lib/utils';
import { useElementWidth } from '@/lib/window/useElementSize';
import { useSelectedInView } from '@/lib/window/useSelectedInView';
import type { LocalDialog } from './local/LocalDialogs';
import { RunningServers } from './local/RunningServers';
import { RequestTab } from './RequestTab';
import type { NewKind, Studio } from './useStudio';
import { useStudioTabs } from './useStudioTabs';
import type { StudioWindow } from './window/useStudioWindow';
import { WorkspaceMenu } from './workspaces/WorkspaceMenu';

/** What works only with the files and ports of this Mac. */
const local = [
  ['sharing', FileOutput, 'Handoff'],
  ['mock', Server, 'Mock server'],
  ['capture', Radio, 'Capture traffic'],
  ['jar', Cookie, 'Cookies and certificates'],
] as const;

type Actions = { studio: Studio; create: (kind: NewKind) => void };

export function StudioHeader({
  studio: s,
  machine,
  setDialog,
  newProtocol,
  create,
  ask,
  studioWindow,
}: Actions & {
  machine: string | undefined;
  newProtocol: () => void;
  setDialog: (kind: 'import' | 'sharing' | 'reload' | LocalDialog) => void;
  ask: () => void;
  studioWindow?: StudioWindow;
}) {
  const { workspace } = s;
  const openingRequest = useRef(false);
  const apart = !!studioWindow?.side;
  const tools = useId();
  const more = useRef<HTMLButtonElement>(null);
  /** From its button, as a dialog gives the keyboard back to what had it and a menu row is gone. */
  const openFromTools = (kind: Parameters<typeof setDialog>[0]) => {
    more.current?.focus();
    setDialog(kind);
  };
  return (
    <header className="flex shrink-0 flex-wrap items-center gap-2 whitespace-nowrap border-b px-4 py-2.5 @max-[54rem]/studio:gap-1 @max-[54rem]/studio:px-2">
      <div className="mr-1 flex items-center gap-2 border-r pr-3">
        <h1 className="font-semibold text-base">API Studio</h1>
        <Badge variant="secondary" className="@max-[48rem]/studio:hidden">
          Beta
        </Badge>
      </div>
      <WorkspaceMenu
        workspace={workspace}
        workspaces={s.workspaces}
        dirty={s.workspaceDirty}
        onSelect={s.switchWorkspace}
        onNew={() => create('workspace')}
        onRename={s.rename}
        onDuplicate={s.duplicate}
        onArchive={s.archive}
        onRestore={s.restore}
      />
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button size="sm" variant="outline">
            <Plus />
            New
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          onCloseAutoFocus={(event) => {
            if (!openingRequest.current) return;
            event.preventDefault();
            openingRequest.current = false;
            create('request');
          }}
        >
          <DropdownMenuItem
            onSelect={() => {
              openingRequest.current = true;
            }}
          >
            New request
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={newProtocol}>New protocol request</DropdownMenuItem>
          {(['collection', 'environment', 'workspace'] as const).map((kind) => (
            <DropdownMenuItem key={kind} onSelect={() => create(kind)}>
              New {kind}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <Button size="sm" variant="outline" onClick={() => setDialog('import')}>
        <Upload />
        Import
      </Button>
      <div className="ml-auto flex flex-wrap items-center justify-end gap-1">
        <span
          className={`max-w-32 truncate text-muted-foreground text-xs ${machine ? '' : '@max-[48rem]/studio:hidden'}`}
          title={machine}
        >
          {machine ?? 'This Mac'}
        </span>
        {!machine && <RunningServers open={setDialog} />}
        {s.busy && !s.exchanges.sending && (
          <Button
            size="sm"
            variant="outline"
            disabled={s.exchanges.stopping}
            onClick={s.exchanges.cancel}
          >
            Cancel request
          </Button>
        )}
        <Button
          size="sm"
          variant={s.dirty ? 'default' : 'ghost'}
          disabled={!s.canSave}
          onClick={s.save}
        >
          <Save />
          {s.pending ? 'Working...' : 'Save all'}
        </Button>
        <Button size="sm" variant="outline" disabled={s.exchanges.sending} onClick={ask}>
          <Sparkles />
          Ask AI
        </Button>
        {studioWindow && (
          // One button, so it keeps the keyboard as Studio moves.
          <Button
            type="button"
            variant={apart ? 'outline' : 'ghost'}
            size={apart ? 'sm' : 'icon-sm'}
            aria-label={apart ? undefined : 'Open in separate window'}
            title={apart ? undefined : 'Open in separate window'}
            className={cn(!apart && 'text-muted-foreground hover:text-foreground')}
            onClick={apart ? studioWindow.bringBack : studioWindow.open}
          >
            {apart ? <PanelTopOpen aria-hidden /> : <AppWindow aria-hidden />}
            {apart && 'Return to Mesa'}
          </Button>
        )}
        <IconButton
          ref={more}
          icon={Ellipsis}
          label="More API tools"
          className="active:bg-picked"
          popoverTarget={tools}
        />
        <div
          id={tools}
          popover="auto"
          className="m-auto w-56 rounded-md border bg-popover p-1 whitespace-normal text-popover-foreground shadow-lg [position-area:bottom_span-left] supports-[position-area:bottom]:inset-auto supports-[position-area:bottom]:m-0"
        >
          {!machine &&
            local.map(([kind, Icon, name]) => (
              <MenuRow
                key={kind}
                popoverTarget={tools}
                popoverTargetAction="hide"
                onClick={() => openFromTools(kind)}
              >
                <Icon /> {name}
              </MenuRow>
            ))}
          <MenuRow
            aria-label="Reload library"
            popoverTarget={tools}
            popoverTargetAction="hide"
            disabled={s.busy}
            onClick={() => (s.dirty ? openFromTools('reload') : s.reload())}
          >
            <RefreshCw /> Reload library
          </MenuRow>
        </div>
      </div>
    </header>
  );
}

export function StudioTabs({
  studio: s,
  toggleLibrary,
  create,
}: Actions & { toggleLibrary: () => void }) {
  const { workspace, request } = s;
  const strip = useRef<HTMLDivElement>(null);
  const width = useElementWidth(strip, 0);
  const tabs = useStudioTabs(s, strip, () => create('request'));
  useSelectedInView(strip, request ? JSON.stringify([workspace.id, request.id, width]) : undefined);
  return (
    <div className="flex shrink-0 items-center gap-2 border-b bg-panel px-2 py-1.5">
      <IconButton icon={PanelLeft} label="Toggle library" onClick={toggleLibrary} />
      <div
        ref={strip}
        role="tablist"
        aria-label="Open requests"
        className="flex min-w-0 flex-1 gap-0.5 overflow-x-auto overflow-y-hidden [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        onKeyDown={(event) => {
          const row = event.target as HTMLElement;
          const tabs = [...event.currentTarget.querySelectorAll('[role=tab]')];
          if (moveAmong(event, tabs, row, true)) {
            (row.ownerDocument.activeElement as HTMLElement | null)?.click();
          }
        }}
      >
        {s.tabs.map((r) => (
          <RequestTab
            key={JSON.stringify([workspace.id, r.id])}
            request={r}
            dirty={tabs.dirty(r)}
            menu={tabs.menuOf(r)}
            active={request === r}
            focusable={r === (request ?? s.tabs[0])}
            open={() => s.open(r)}
            close={() => tabs.close(r)}
          />
        ))}
      </div>
      {tabs.question && (
        <ActionDialog
          testId="api-close-unsaved"
          title={tabs.question.title}
          description="Edits stay in the collection until you reload or quit. Press ⌘S first to save a tab."
          onCancel={tabs.question.cancel}
          onSubmit={tabs.question.confirm}
          submit={{
            label: tabs.question.label,
            testId: 'api-confirm-close-tab',
            disabled: false,
          }}
        />
      )}
      <IconButton icon={Plus} label="Add request" onClick={() => create('request')} />
      <div className="flex w-36 max-w-[38%] items-center @max-[60rem]/studio:w-28">
        <Layers aria-hidden className="size-4 shrink-0 text-muted-foreground" />
        <NativeSelect
          size="sm"
          className="border-transparent pl-2 text-[13px] shadow-none dark:bg-transparent"
          aria-label="Active environment"
          value={s.activeEnv}
          onChange={(e) => s.activate(e.target.value)}
        >
          <option value="">No environment</option>
          {workspace.environments.map((e) => (
            <option key={e.id} value={e.id}>
              {e.name}
            </option>
          ))}
        </NativeSelect>
      </div>
    </div>
  );
}
