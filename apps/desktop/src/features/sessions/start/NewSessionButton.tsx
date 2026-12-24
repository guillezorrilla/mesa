import type { ProjectRow } from '@mesa/core';
import { Plus } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { useSignInContext } from '@/features/organization/useSignIn';
import { StartChooser } from '@/features/tickets/start/StartChooser';
import { useNavigate } from '@/lib/window/useNavigate';

/** A project's +: the start chooser on it, with no ticket; the session it starts is then shown. */
export function NewSessionButton(props: { project: ProjectRow; projects: readonly ProjectRow[] }) {
  const { project } = props;
  const signIn = useSignInContext();
  const navigate = useNavigate();
  const [choosing, setChoosing] = useState(false);
  return (
    <>
      <IconButton
        label={`New session in ${project.label}`}
        icon={Plus}
        size="icon-xs"
        disabled={signIn?.locked}
        onClick={() => setChoosing(true)}
      />
      {choosing && (
        <StartChooser
          projects={props.projects}
          project={project.name}
          onStarted={(id) => {
            setChoosing(false);
            navigate?.({ kind: 'session', id });
          }}
          onClose={() => setChoosing(false)}
        />
      )}
    </>
  );
}
