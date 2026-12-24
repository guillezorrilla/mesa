import type { SkillInventoryRow } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { SkillPanel } from './SkillPanel';
import type { SkillPolicy } from './useSkillPolicy';

/** An installed skill's page: a Mesa skill's enable buttons, and why any skill is on or off. */
export function InstalledSkillPanel(props: {
  project: string;
  row: SkillInventoryRow;
  policy: SkillPolicy;
  onBack: () => void;
  onSaved: () => Promise<void>;
  onDirtyChange: (dirty: boolean) => void;
}) {
  const { row, policy } = props;
  // On through sessions.guidelines: Settings owns it, so the policy buttons would only fail.
  const { profile: inProfile, project: inProject, setting: bySetting } = policy.on(row.name);
  return (
    <section data-testid="skills-workspace">
      <SkillPanel
        key={row.id}
        project={props.project}
        row={row}
        onBack={props.onBack}
        onSaved={props.onSaved}
        onDirtyChange={props.onDirtyChange}
        actions={
          row.source === 'mesa' &&
          !bySetting && (
            <>
              <Button
                size="sm"
                variant="outline"
                disabled={policy.acting || !policy.read.profile}
                onClick={() => void policy.toggle(row)}
              >
                {inProfile ? 'Disable in profile' : 'Enable in profile'}
              </Button>
              {(!inProfile || inProject) && (
                <Button
                  size="sm"
                  variant="outline"
                  disabled={policy.acting || !policy.read.project}
                  onClick={() => void policy.toggleProject(row, !inProject)}
                >
                  {inProject && inProfile
                    ? 'Remove project override'
                    : inProject
                      ? 'Disable in project'
                      : 'Enable in project'}
                </Button>
              )}
            </>
          )
        }
        notes={
          <>
            {row.invalidReason && <p>{row.invalidReason}</p>}
            {row.enabled && row.source === 'mesa' && !inProfile && inProject && (
              <p>Enabled by the project's mesa.yaml skill policy.</p>
            )}
            {row.source === 'mesa' && inProfile && <p>Enabled by the profile in every project.</p>}
            {bySetting && (
              <p>Enabled in every project by Settings &gt; Sessions &gt; Agent guidelines.</p>
            )}
            {row.conflicts.length > 0 && (
              <p className="break-all text-state-waiting">
                Same-name skill also found at {row.conflicts.join(', ')}. The provider decides which
                to offer; Mesa does not choose a winner.
              </p>
            )}
          </>
        }
      />
    </section>
  );
}
