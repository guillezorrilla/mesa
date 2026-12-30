import {
  FileDiff,
  FileOutput,
  PanelLeft,
  Plus,
  RefreshCw,
  Save,
  Sparkles,
  Upload,
  X,
} from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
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
  return (
    <header className="flex shrink-0 items-center gap-2 overflow-x-auto whitespace-nowrap border-b px-4 py-2.5">
      <div className="mr-1 flex items-center gap-2 border-r pr-3">
        <h1 className="font-semibold text-base">API Studio</h1>
        <Badge variant="secondary">Beta</Badge>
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
      {!machine && (
        <Button size="sm" variant="outline" onClick={() => setDialog('sharing')}>
          <FileOutput /> Handoff
        </Button>
      )}
      {!machine && (
        <Button size="sm" variant="outline" onClick={() => setDialog('contract')}>
          <FileDiff />
          Contract
        </Button>
      )}
      <span className="ml-auto text-muted-foreground text-xs">{machine ?? 'This Mac'}</span>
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
      <IconButton
        label="Reload library"
        icon={RefreshCw}
        disabled={s.busy}
        onClick={() => (s.dirty ? setDialog('reload') : s.reload())}
      />
      <Button
        size="sm"
        variant={s.dirty ? 'default' : 'ghost'}
        disabled={!s.canSave}
        onClick={s.save}
      >
        <Save />
        {s.pending ? 'Working...' : 'Save all'}
      </Button>
      <Button size="sm" variant="secondary" disabled={s.exchanges.sending} onClick={() => ask()}>
        <Sparkles />
        Ask AI
      </Button>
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
    <div className="flex shrink-0 items-center gap-2 border-b bg-panel px-2 py-1">
      <IconButton icon={PanelLeft} label="Toggle library" onClick={toggleLibrary} />
      <div className="flex min-w-0 flex-1 gap-1 overflow-x-auto">
        {s.tabs.map((r) => (
          <div
            key={r.id}
            aria-current={request === r}
            className="flex items-center rounded-md aria-current:bg-picked"
          >
            <Button variant="ghost" size="sm" onClick={() => s.open(r)}>
              <span className={`font-mono text-xs ${methodColor(r.method)}`}>
                {r.client?.kind ?? r.method}
              </span>
              <span className="max-w-40 truncate">{r.name}</span>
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
      <div className="w-44">
        <NativeSelect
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
