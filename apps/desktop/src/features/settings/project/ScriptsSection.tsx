import type { Config, ProjectRow } from '@mesa/core';
import { Play, ShieldAlert, Trash2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import type { PendingScripts } from './ApproveScriptsDialog';
import { ScriptRow } from './ScriptRow';

/** The project's worktree scripts, and the ones that wait for this profile's approval. */
export function ScriptsSection(props: {
  project: ProjectRow;
  /** The profile's own, which an empty field uses. */
  profile: Config['worktrees'];
  disabled: boolean;
  onSave: (path: string, value: unknown) => void;
  pending: PendingScripts;
  /** Shows the waiting scripts, to approve them. */
  onReview: () => void;
}) {
  const { profile } = props;
  const worktrees = props.project.overrides.worktrees ?? {};
  return (
    <SettingSection
      id="project-scripts"
      title="Scripts"
      description="This project's worktree setup and teardown, run only once this profile approves them"
    >
      {props.pending.length > 0 && (
        <SettingRow
          icon={ShieldAlert}
          tone="danger"
          title="Scripts waiting for approval"
          description="This project's mesa.yaml names commands this profile has not approved. Mesa refuses to run them until you approve them."
          keywords="project approve trust"
          control={
            <Button size="sm" variant="outline" disabled={props.disabled} onClick={props.onReview}>
              Review
            </Button>
          }
        />
      )}
      <ScriptRow
        script="setup"
        title="Bootstrap script"
        icon={Play}
        value={worktrees.setup}
        profile={profile.setup}
        acting={props.disabled}
        onSave={(value) => props.onSave('worktrees.setup', value)}
      />
      <ScriptRow
        script="teardown"
        title="Teardown script"
        icon={Trash2}
        value={worktrees.teardown}
        profile={profile.teardown}
        acting={props.disabled}
        onSave={(value) => props.onSave('worktrees.teardown', value)}
      />
    </SettingSection>
  );
}
