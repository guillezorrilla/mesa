import type { Config, JoinedLibrary, SkillInventoryRow } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';
import { SkillPanel } from '@/features/skills/SkillPanel';
import { OwnCopyActions } from './OwnCopyActions';
import { OwnCopyNote } from './OwnCopyNote';
import { useCompanySkill } from './useCompanySkill';

/** A company Skill's page: its text, changed here as an own copy, its history and its switch. */
export function CompanySkillPanel(props: {
  library: JoinedLibrary;
  project: string;
  row: SkillInventoryRow;
  editor: Config['editor'];
  onBack: () => void;
  onChanged: () => Promise<unknown>;
  onDirtyChange: (dirty: boolean) => void;
}) {
  const { library, row } = props;
  const skill = useCompanySkill({ library, skill: row.name, onChanged: props.onChanged });
  const { copy } = skill;
  return (
    <>
      <SkillPanel
        // Another text is in use once a copy is made, used or given up.
        key={`${row.id}:${copy?.used}:${library.version.commit}`}
        project={props.project}
        row={row}
        editor={props.editor}
        onBack={props.onBack}
        onSaved={async () => {}}
        onDirtyChange={props.onDirtyChange}
        // A copy that waits to be read is not written over.
        onSaveCopy={copy && !copy.used ? undefined : skill.save}
        actions={
          <>
            {!copy && (
              <Button
                size="sm"
                variant="outline"
                disabled={skill.acting}
                onClick={() => void skill.turn(false)}
              >
                Switch off
              </Button>
            )}
            <Button size="sm" variant="outline" onClick={() => skill.show('history')}>
              History
            </Button>
            <OwnCopyActions library={library} skill={skill} />
          </>
        }
        notes={
          <p>
            {copy ? (
              <OwnCopyNote library={library} copy={copy} />
            ) : (
              `From ${library.name}, checked ${timeAgo(library.checkedAt, Date.now())}.`
            )}
          </p>
        }
      />
      {skill.dialog}
    </>
  );
}
