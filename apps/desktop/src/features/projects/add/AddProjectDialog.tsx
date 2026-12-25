import { FolderOpen, FolderPlus, Plus } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { warningOf } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';

export function AddProjectDialog(props: {
  onCancel: () => void;
  onRegistered: () => Promise<void>;
  returnFocus?: HTMLElement | null;
}) {
  const [path, setPath] = useState('');
  const [name, setName] = useState('');
  const { pickFolder } = usePlatform();
  const { machine } = usePlace();
  const { acting, act } = useAct();
  const run = useRun();
  return (
    <ActionDialog
      testId="add-project-dialog"
      title={
        <span className="flex items-center gap-2">
          <FolderPlus aria-hidden className="size-5 text-muted-foreground" />
          Add project
        </span>
      }
      description={
        machine
          ? `Give the path of a project folder that is on ${machine}.`
          : 'Choose a local project folder.'
      }
      submit={{
        label: (
          <>
            <Plus aria-hidden /> Add
          </>
        ),
        testId: 'register-folder',
        disabled: acting || !path.trim(),
      }}
      onCancel={() => !acting && props.onCancel()}
      returnFocus={props.returnFocus}
      onSubmit={() => {
        if (!path.trim()) return;
        void act(async () => {
          const label = name.trim();
          const registered = await run('projects.register', {
            path: path.trim(),
            ...(label ? { label } : {}),
          });
          if (!registered) return undefined;
          await props.onRegistered();
          props.onCancel();
          return warningOf(registered);
        });
      }}
    >
      <div className="space-y-2">
        <Label htmlFor="project-path">Path</Label>
        <div className="flex items-center gap-2">
          <Input
            id="project-path"
            data-testid="project-path"
            placeholder="/path/to/project"
            className="font-mono"
            value={path}
            disabled={acting}
            onChange={(event) => setPath(event.target.value)}
          />
          {/* The Mac's picker sees only the Mac. */}
          {!machine && (
            <Button
              type="button"
              variant="ghost"
              size="icon"
              aria-label="Choose project folder"
              disabled={acting}
              onClick={() =>
                void act(async () => {
                  const chosen = await pickFolder();
                  if (chosen) setPath(chosen);
                  return undefined;
                })
              }
            >
              <FolderOpen aria-hidden />
            </Button>
          )}
        </div>
      </div>
      <div className="space-y-2">
        <Label htmlFor="project-name">Name (optional)</Label>
        <Input
          id="project-name"
          placeholder="My project"
          value={name}
          maxLength={80}
          disabled={acting}
          onChange={(event) => setName(event.target.value)}
        />
      </div>
    </ActionDialog>
  );
}
