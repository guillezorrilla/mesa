import { CodeXml } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useFixInCode } from './useFixInCode';

/** The button that fixes an answer's finding in code, asking for the project when none is known. */
export function FixInCode(props: Parameters<typeof useFixInCode>[0]) {
  const fix = useFixInCode(props);
  const { turn, ask } = props;
  // A proposal made in the project has its own start, and a started fix its own link.
  const proposed = !ask.general && turn.kind !== 'ask' && turn.reply?.includes('```mesa-fix');
  if (turn.fix || proposed) return null;
  return (
    <>
      <Button type="button" size="sm" className="col-span-full text-xs" onClick={fix.fix}>
        <CodeXml aria-hidden />
        {fix.acting && !fix.choosing ? 'Starting...' : 'Fix in code'}
      </Button>
      {!fix.choosing && <ErrorLine className="col-span-full">{fix.error}</ErrorLine>}
      {fix.choosing && <ProjectDialog {...fix} />}
    </>
  );
}

function ProjectDialog(props: ReturnType<typeof useFixInCode>) {
  const [project, setProject] = useState('');
  return (
    <ActionDialog
      testId="api-fix-project"
      title="Fix in code"
      description="Choose the project that holds this API's code. A session starts there in a new worktree."
      error={props.error}
      submit={{
        label: props.acting ? 'Starting...' : 'Start fix session',
        testId: 'confirm-api-fix-project',
        disabled: props.acting || !project,
      }}
      onSubmit={() => props.pick(project)}
      onCancel={props.cancel}
    >
      <ProjectField
        framed
        projects={props.projects}
        value={project}
        onChange={setProject}
        disabled={props.acting}
      />
    </ActionDialog>
  );
}
