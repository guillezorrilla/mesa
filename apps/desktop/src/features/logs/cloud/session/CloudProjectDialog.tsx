import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useCommand } from '@/lib/calls/useCommand';

/**
 * Which registered project a session from the Logs tab starts in, or whose code Ask reads: General
 * unless `initial` names one. With `remember`, it offers to keep the choice for that service.
 */
export function CloudProjectDialog(props: {
  title: string;
  description: string;
  initial?: string;
  remember?: string;
  /** The button's label: Start session unless told. */
  submit?: string;
  onPick: (project: string, remember: boolean) => void;
  onCancel: () => void;
}) {
  const projects = useCommand('projects.list');
  const [project, setProject] = useState(props.initial ?? GENERAL_PROJECT);
  const [remember, setRemember] = useState(true);
  return (
    <ActionDialog
      testId="cloud-project-dialog"
      title={props.title}
      description={props.description}
      submit={{
        label: props.submit ?? 'Start session',
        testId: 'confirm-cloud-project',
        disabled: false,
      }}
      onSubmit={() => props.onPick(project, Boolean(props.remember) && remember)}
      onCancel={props.onCancel}
    >
      <div className="grid gap-3">
        <ProjectField
          aria-label="Project"
          general
          projects={projects.data}
          value={project}
          onChange={(event) => setProject(event.currentTarget.value)}
        />
        {props.remember && (
          <Label className="gap-2 text-xs font-normal text-muted-foreground">
            <Checkbox checked={remember} onCheckedChange={(on) => setRemember(on === true)} />
            Use this project for {props.remember} from now on
          </Label>
        )}
      </div>
    </ActionDialog>
  );
}
