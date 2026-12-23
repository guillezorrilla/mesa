import type { JoinedLibrary } from '@mesa/core';
import { FilePen } from 'lucide-react';
import { OwnCopyActions } from '@/features/library/ownCopy/OwnCopyActions';
import { OwnCopyNote } from '@/features/library/ownCopy/OwnCopyNote';
import { useCompanySkill } from '@/features/library/skill/useCompanySkill';
import { SettingRow } from '../SettingRow';

/** One own copy of a company Skill: how it stands, and what can be done with it. */
export function OwnCopyRow(props: {
  library: JoinedLibrary;
  skill: string;
  onChanged: () => Promise<unknown>;
}) {
  const { library } = props;
  const skill = useCompanySkill(props);
  return (
    <>
      <SettingRow
        icon={FilePen}
        title={props.skill}
        description={skill.copy && <OwnCopyNote library={library} copy={skill.copy} />}
        keywords="library own version propose pull request"
        control={
          <span className="flex gap-2">
            <OwnCopyActions library={library} skill={skill} />
          </span>
        }
      />
      {skill.dialog}
    </>
  );
}
