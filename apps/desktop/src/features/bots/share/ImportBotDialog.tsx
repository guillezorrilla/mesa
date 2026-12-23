import type { BotImportPlan, ProjectRow } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { FileInput } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { said } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import { botLabel, botName } from '../botName';
import type { Bots } from '../useBots';
import { BotFileContents } from './BotFileContents';
import { LeftOut } from './LeftOut';

/** Makes a bot from a file of another, once the person has seen what is in it and what is left out. */
export function ImportBotDialog(props: {
  bots: Bots;
  projects: readonly ProjectRow[] | undefined;
}) {
  const { bots } = props;
  const call = useCall();
  const { pickFile } = usePlatform();
  const { act, acting } = useAct();
  const [file, setFile] = useState<{ path: string; plan: BotImportPlan }>();
  const [refused, setRefused] = useState<string>();
  const [name, setName] = useState('');
  const [project, setProject] = useState(GENERAL_PROJECT);
  const choose = () =>
    void act(async () => {
      const path = await pickFile();
      if (!path) return undefined;
      const reply = await call('bots.importCheck', { file: path });
      setFile(reply.ok ? { path, plan: reply.data } : undefined);
      setRefused(reply.ok ? undefined : reply.error.message);
      if (reply.ok) setName(reply.data.name);
      return undefined;
    });
  return (
    <ActionDialog
      testId="import-bot-dialog"
      title="Import a bot"
      description="Makes a bot from a file of another. Its rules and check-ins start switched off, and it asks before it acts."
      size="wide"
      submit={{
        label: 'Import',
        testId: 'import-bot',
        disabled: acting || !file || !botName(name),
      }}
      onCancel={() => bots.closeDialog()}
      onSubmit={() =>
        void act(async () => {
          if (!file) return undefined;
          const reply = await call('bots.import', {
            file: file.path,
            name: botName(name),
            project: project === GENERAL_PROJECT ? undefined : project,
          });
          if (!reply.ok) {
            setRefused(reply.error.message);
            return undefined;
          }
          await bots.refresh();
          bots.closeDialog();
          return said(`Imported ${botLabel(reply.data.name)}`, reply.data);
        })
      }
    >
      <div className="flex min-w-0 items-center gap-2 text-sm">
        <Button type="button" variant="outline" size="sm" disabled={acting} onClick={choose}>
          <FileInput aria-hidden /> {file ? 'Choose another' : 'Choose a file'}
        </Button>
        <span className="truncate text-muted-foreground" title={file?.path}>
          {file?.path.split('/').at(-1)}
        </span>
      </div>
      <ErrorLine>{refused}</ErrorLine>
      {file && (
        <>
          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-2">
              <Label htmlFor="import-bot-name">Name here</Label>
              <Input
                id="import-bot-name"
                value={name}
                onChange={({ target }) => setName(target.value)}
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="import-bot-project">Project</Label>
              <ProjectField
                id="import-bot-project"
                projects={props.projects ? [...props.projects] : undefined}
                general
                value={project}
                onChange={({ target }) => setProject(target.value)}
              />
            </div>
          </div>
          <BotFileContents file={file.plan.contents} />
          <LeftOut skipped={file.plan.skipped} />
        </>
      )}
    </ActionDialog>
  );
}
