import type { Config, JoinedLibrary, SkillInventoryRow } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';
import { SkillPanel } from '@/features/skills/SkillPanel';
import { useCommand } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { approvedWords, toRead } from '../libraryWords';
import { OwnCopyActions } from '../ownCopy/OwnCopyActions';
import { OwnCopyNote } from '../ownCopy/OwnCopyNote';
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
  const now = useNow();
  const { library, row } = props;
  const skill = useCompanySkill({ library, skill: row.name, onChanged: props.onChanged });
  const { copy } = skill;
  const last = useCommand('library.history', { skill: row.name }).data?.versions[0];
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
        onSaveCopy={copy && toRead(copy) ? undefined : skill.save}
        actions={
          <>
            <Button
              size="sm"
              variant="outline"
              disabled={skill.acting}
              onClick={() => void skill.turn(false)}
            >
              Switch off
            </Button>
            <Button size="sm" variant="outline" onClick={() => skill.show('history')}>
              History
            </Button>
            <OwnCopyActions library={library} skill={skill} />
          </>
        }
        notes={
          <>
            {last && (
              <p>
                From {library.name}. Last changed {last.at && `${timeAgo(last.at, now)} `}by{' '}
                {last.author}, {approvedWords(library, { ...last, number: last.version })}.
              </p>
            )}
            {copy && (
              <p>
                <OwnCopyNote library={library} copy={copy} />
              </p>
            )}
          </>
        }
      />
      {skill.dialog}
    </>
  );
}
