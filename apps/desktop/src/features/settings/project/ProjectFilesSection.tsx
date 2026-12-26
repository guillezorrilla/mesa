import type { ProjectRow } from '@mesa/core';
import { FolderOpen } from 'lucide-react';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import { useSettings } from '../useSettings';
import { profileValue } from './profileValue';

/** Where this project's files open, when that is not where the profile says. */
export function ProjectFilesSection(props: {
  project: ProjectRow;
  disabled: boolean;
  onSave: (path: string, value: unknown) => void;
}) {
  const { openIn } = useSettings().config.editor;
  return (
    <SettingSection
      id="project-files"
      title="Files"
      description="Where a click on one of this project's files opens it"
    >
      <SettingRow
        icon={FolderOpen}
        title="Open files in"
        description={profileValue(openIn === 'mesa' ? 'Mesa' : 'your editor', '')}
        keywords="project files external editor"
        htmlFor="project-open-in"
        control={
          <NativeSelect
            id="project-open-in"
            className="min-w-40"
            value={props.project.overrides.editor?.openIn ?? ''}
            disabled={props.disabled}
            onChange={(event) =>
              props.onSave('editor.openIn', event.currentTarget.value || undefined)
            }
          >
            <NativeSelectOption value="">Use profile setting</NativeSelectOption>
            <NativeSelectOption value="mesa">Mesa</NativeSelectOption>
            <NativeSelectOption value="external">My editor</NativeSelectOption>
          </NativeSelect>
        }
      />
    </SettingSection>
  );
}
