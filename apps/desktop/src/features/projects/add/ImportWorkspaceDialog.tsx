import type { DiscoveredProject } from '@mesa/core';
import { FolderOpen } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { warningOf } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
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
import { Label } from '@/components/ui/label';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useTypedGuard } from '@/lib/window/useTypedGuard';
import { DiscoveredProjectRow } from '../discovery/DiscoveredProjectRow';

export function ImportWorkspaceDialog(props: {
  onCancel: () => void;
  onRegistered: () => Promise<void>;
  returnFocus?: HTMLElement | null;
}) {
  const [path, setPath] = useState('');
  const [discovered, setDiscovered] = useState<DiscoveredProject[]>();
  const { pickFolder } = usePlatform();
  const { acting, act } = useAct();
  const run = useRun();
  const guard = useTypedGuard(undefined, true);
  // Once it is scanned, each import is done as it is pressed.
  const leave = () => (discovered ? props.onCancel() : guard.leave(props.onCancel));
  const changePath = (value: string) => {
    setPath(value);
    setDiscovered(undefined);
  };
  return (
    <Dialog open onOpenChange={(open) => !open && !acting && leave()}>
      <DialogContent
        setup
        {...guard.watch}
        data-testid="import-workspace-dialog"
        size="medium"
        className="max-h-[calc(100vh-2rem)] overflow-y-auto"
        onCloseAutoFocus={
          props.returnFocus
            ? (event) => {
                event.preventDefault();
                props.returnFocus?.focus();
              }
            : undefined
        }
      >
        <DialogHeader>
          <DialogTitle>Import a workspace</DialogTitle>
          <DialogDescription>
            Scan a folder, then choose which projects to import.
          </DialogDescription>
        </DialogHeader>
        <form
          className="space-y-2"
          onSubmit={(event) => {
            event.preventDefault();
            if (!path.trim()) return;
            void act(async () => {
              const found = await run('projects.discover', { path: path.trim() });
              if (found) setDiscovered(found);
              return undefined;
            });
          }}
        >
          <Label htmlFor="workspace-path">Workspace path</Label>
          <div className="flex items-center gap-2">
            <Input
              id="workspace-path"
              placeholder="/path/to/workspace"
              className="font-mono"
              value={path}
              disabled={acting}
              onChange={(event) => changePath(event.target.value)}
            />
            <IconButton
              size="icon"
              icon={FolderOpen}
              label="Choose workspace folder"
              disabled={acting}
              onClick={() =>
                void act(async () => {
                  const chosen = await pickFolder();
                  if (chosen) changePath(chosen);
                  return undefined;
                })
              }
            />
            <Button type="submit" data-testid="discover-projects" disabled={acting || !path.trim()}>
              {acting ? 'Working...' : 'Scan'}
            </Button>
          </div>
        </form>
        {discovered && (
          <div data-testid="discovered-projects" className="max-h-80 space-y-2 overflow-y-auto">
            {discovered.length === 0 && (
              <Muted>No projects found within three folder levels.</Muted>
            )}
            {discovered.map((candidate) => (
              <DiscoveredProjectRow
                key={candidate.path}
                project={candidate}
                verb="Import"
                disabled={acting}
                onRegister={() =>
                  void act(async () => {
                    const registered = await run('projects.register', { path: candidate.path });
                    if (!registered) return undefined;
                    setDiscovered((rows) =>
                      rows?.map((row) =>
                        row.path === candidate.path ? { ...row, registered: true } : row,
                      ),
                    );
                    await props.onRegistered();
                    return warningOf(registered);
                  })
                }
              />
            ))}
          </div>
        )}
        <DialogFooter>
          <Button type="button" variant="outline" disabled={acting} onClick={leave}>
            {discovered ? 'Done' : 'Cancel'}
          </Button>
        </DialogFooter>
        {guard.ask}
      </DialogContent>
    </Dialog>
  );
}
