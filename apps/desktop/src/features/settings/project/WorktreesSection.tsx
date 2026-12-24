import type { Config, ProjectRow } from '@mesa/core';
import { GitBranch, RefreshCw } from 'lucide-react';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { orInherit } from '../controls/orInherit';
import { TextField } from '../controls/TextField';
import { commaList } from '../controls/textLists';
import { Held } from '../Held';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import { profileValue } from './profileValue';

const branch = (text: string) => ({ value: text.trim() || undefined });

/** What the project's new worktrees start with, over the profile's own. */
export function WorktreesSection(props: {
  project: ProjectRow;
  /** The profile's own, which an empty field uses. */
  profile: Config['worktrees'];
  disabled: boolean;
  onSave: (path: string, value: unknown) => void;
}) {
  const { profile } = props;
  const worktrees = props.project.overrides.worktrees ?? {};
  return (
    <SettingSection
      id="project-worktrees"
      title="Worktrees"
      description="What this project's new worktrees start with; an empty field uses the profile's"
    >
      <SettingRow
        icon={GitBranch}
        title="Default base branch"
        description={profileValue(profile.base, 'the current branch')}
        keywords="project base branch"
        htmlFor="project-worktree-base"
        control={
          <Held id="project-worktree-base" path="worktrees.base" value={profile.base ?? 'Empty'}>
            <TextField
              id="project-worktree-base"
              value={worktrees.base ?? ''}
              placeholder={profile.base ?? 'e.g. main'}
              parse={branch}
              onSave={(value) => props.onSave('worktrees.base', value)}
            />
          </Held>
        }
      />
      <SettingRow
        icon={RefreshCw}
        title="Fetch before creating worktree"
        description={profileValue(profile.fetch, 'off')}
        keywords="project fetch"
        htmlFor="project-worktree-fetch"
        control={
          <Held
            id="project-worktree-fetch"
            path="worktrees.fetch"
            value={profile.fetch ? 'On' : 'Off'}
          >
            <NativeSelect
              id="project-worktree-fetch"
              className="min-w-40"
              value={worktrees.fetch === undefined ? '' : String(worktrees.fetch)}
              disabled={props.disabled}
              onChange={(event) => {
                const value = event.currentTarget.value;
                props.onSave('worktrees.fetch', value ? value === 'true' : undefined);
              }}
            >
              <NativeSelectOption value="">Use profile setting</NativeSelectOption>
              <NativeSelectOption value="true">On</NativeSelectOption>
              <NativeSelectOption value="false">Off</NativeSelectOption>
            </NativeSelect>
          </Held>
        }
      />
      <SettingRow
        title="Carry ignored files and folders"
        description={profileValue(profile.carry, 'none')}
        keywords="project carry ignored"
        htmlFor="project-worktree-carry"
        control={
          <TextField
            id="project-worktree-carry"
            value={worktrees.carry?.join(', ') ?? ''}
            placeholder="e.g. node_modules, .env"
            parse={orInherit(commaList)}
            onSave={(value) => props.onSave('worktrees.carry', value)}
          />
        }
      />
      <SettingRow
        title="Sparse checkout directories"
        description={profileValue(profile.sparseDirectories, 'everything')}
        keywords="project sparse"
        htmlFor="project-worktree-sparse"
        control={
          <TextField
            id="project-worktree-sparse"
            value={worktrees.sparseDirectories?.join(', ') ?? ''}
            placeholder="e.g. apps/web, packages"
            parse={orInherit(commaList)}
            onSave={(value) => props.onSave('worktrees.sparseDirectories', value)}
          />
        }
      />
    </SettingSection>
  );
}
