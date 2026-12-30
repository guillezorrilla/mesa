import {
  Ellipsis,
  FileDiff,
  FileOutput,
  Layers,
  PanelLeft,
  Plus,
  RefreshCw,
  Save,
  Sparkles,
  Upload,
  X,
} from 'lucide-react';
import { useId } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { MenuRow } from '@/components/controls/MenuRow';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { NativeSelect } from '@/components/ui/native-select';
import { methodColor } from './editor/methodColor';
import type { NewKind, Studio } from './useStudio';
import { WorkspaceMenu } from './workspaces/WorkspaceMenu';

const localTools = [
  { id: 'sharing', label: 'Handoff', icon: FileOutput },
  { id: 'contract', label: 'API specs', icon: FileDiff },
] as const;

type Actions = { studio: Studio; create: (kind: NewKind) => void };

export function StudioHeader({
  studio: s,
  machine,
  setDialog,
  create,
  ask,
}: Actions & {
  machine: string | undefined;
  setDialog: (kind: 'import' | 'sharing' | 'contract' | 'reload') => void;
  ask: () => void;
}) {
  const { workspace, collection } = s;
  const tools = useId();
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
        <DropdownMenuContent>
          {(['request', 'collection', 'environment', 'workspace'] as const).map((kind) => (
            <DropdownMenuItem
              key={kind}
              disabled={kind === 'request' && !collection}
              onSelect={() => create(kind)}
            >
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
        <IconButton
          icon={Ellipsis}
          label="More API tools"
          className="active:bg-picked"
          popoverTarget={tools}
        />
        <div
          id={tools}
          popover="auto"
          className="m-auto w-44 rounded-md border bg-popover p-1 whitespace-normal text-popover-foreground shadow-lg [position-area:bottom_span-left] supports-[position-area:bottom]:inset-auto supports-[position-area:bottom]:m-0"
        >
          {!machine &&
            localTools.map(({ id, label, icon: Icon }) => (
              <MenuRow
                key={id}
                popoverTarget={tools}
                popoverTargetAction="hide"
                onClick={() => setDialog(id)}
              >
                <Icon /> {label}
              </MenuRow>
            ))}
          <MenuRow
            aria-label="Reload library"
            popoverTarget={tools}
            popoverTargetAction="hide"
            disabled={s.busy}
            onClick={() => (s.dirty ? setDialog('reload') : s.reload())}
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
  const { workspace, request, collection } = s;
  return (
    <div className="flex shrink-0 items-center gap-2 border-b bg-panel px-2 py-1.5">
      <IconButton icon={PanelLeft} label="Toggle library" onClick={toggleLibrary} />
      <div className="flex min-w-0 flex-1 gap-1 overflow-x-auto">
        {s.tabs.map((r) => (
          <div
            key={r.id}
            aria-current={request === r}
            className="flex min-w-32 items-center rounded-md aria-current:bg-picked"
          >
            <Button
              variant="ghost"
              className="min-w-0 shrink px-2 pr-1"
              title={r.name}
              size="sm"
              onClick={() => s.open(r)}
            >
              <span className={`font-mono text-[11px] font-semibold ${methodColor(r.method)}`}>
                {r.client?.kind ?? r.method}
              </span>
              <span className="max-w-40 truncate font-normal text-[13px]">{r.name}</span>
            </Button>
            <IconButton
              icon={X}
              size="icon-xs"
              label={`Close ${r.name}`}
              onClick={() => s.close(r.id)}
            />
          </div>
        ))}
        {collection && (
          <IconButton icon={Plus} label="Add request" onClick={() => create('request')} />
        )}
      </div>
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
