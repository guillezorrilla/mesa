import { currentTerminalTheme, TERMINAL_PALETTE_CHOICES } from '@mesa/core/browser';
import { FolderGit2, Palette, ScrollText } from 'lucide-react';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { label, options } from '../controls/options';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import { useSettings } from '../useSettings';
import { AdvisorSection } from './AdvisorSection';
import { ApproveScriptsDialog } from './ApproveScriptsDialog';
import { CheckRow } from './CheckRow';
import { ProjectFilesSection } from './ProjectFilesSection';
import { profileValue } from './profileValue';
import { RecipeRow } from './RecipeRow';
import { ScriptsSection } from './ScriptsSection';
import { useProjectOverrides } from './useProjectOverrides';
import { WorktreesSection } from './WorktreesSection';

/**
 * One project's overrides of the profile's worktree settings, git text recipes and terminal theme, saved in its
 * mesa.yaml through `mesa projects set`; each row names the profile value it otherwise inherits.
 * Scripts its mesa.yaml names that this profile has not approved are shown, exactly, for approval.
 */
export function ProjectSettingsPanel(props: {
  /** The project it opens on. */
  project?: string;
  onChanged: () => void;
}) {
  const { config } = useSettings();
  const overrides = useProjectOverrides(props);
  const { project, acting, save, reviewing } = overrides;
  const themes = options(TERMINAL_PALETTE_CHOICES);
  const theme = project?.overrides.terminal?.theme;
  return (
    <>
      <SettingSection
        id="project"
        title="Project"
        description="Settings a project overrides travel with it in its mesa.yaml"
      >
        <SettingRow
          icon={FolderGit2}
          title="Project"
          description={project ? project.path : 'Register a project to override settings for it.'}
          htmlFor="project-settings-project"
          control={
            <div className="w-56">
              <ProjectField
                id="project-settings-project"
                framed
                projects={overrides.projects}
                value={project?.name ?? ''}
                disabled={acting}
                onChange={overrides.choose}
              />
            </div>
          }
        />
      </SettingSection>
      {project && (
        <div key={project.name} className="space-y-8">
          <ProjectFilesSection project={project} disabled={acting} onSave={save} />
          <SettingSection
            id="project-terminal"
            title="Terminal"
            description="How this project's session terminals look"
          >
            <SettingRow
              icon={Palette}
              title="Terminal theme override"
              description={profileValue(
                label(currentTerminalTheme(config.terminal.theme)),
                'follow',
              )}
              keywords="project terminal theme"
              htmlFor="project-terminal-theme"
              control={
                <NativeSelect
                  id="project-terminal-theme"
                  className="min-w-40"
                  value={theme ? currentTerminalTheme(theme) : ''}
                  disabled={acting}
                  onChange={(event) =>
                    save('terminal.theme', event.currentTarget.value || undefined)
                  }
                >
                  <NativeSelectOption value="">Use profile setting</NativeSelectOption>
                  {themes.map(([value, label]) => (
                    <NativeSelectOption key={value} value={value}>
                      {label}
                    </NativeSelectOption>
                  ))}
                </NativeSelect>
              }
            />
          </SettingSection>
          <SettingSection
            id="project-logs"
            title="Logs"
            description="The Logs panel beside this project's sessions"
          >
            <SettingRow
              icon={ScrollText}
              title="Logs panel"
              description={profileValue(config.logs.panel, 'on')}
              keywords="project logs panel docker server intellij hide"
              htmlFor="project-logs-panel"
              control={
                <Switch
                  id="project-logs-panel"
                  checked={project.logsPanel}
                  disabled={acting}
                  // The profile's value leaves the override out, so a later profile change applies.
                  onCheckedChange={(shown) =>
                    save('logs.panel', shown === config.logs.panel ? undefined : shown)
                  }
                />
              }
            />
          </SettingSection>
          <WorktreesSection
            project={project}
            profile={config.worktrees}
            disabled={acting}
            onSave={save}
          />
          <SettingSection
            id="project-git-text"
            title="Git text"
            description="What an agent is asked to write for this project's commits and pull requests"
          >
            <RecipeRow
              id="project-commit-recipe"
              path="git.commitMessageRecipe"
              title="Commit message recipe"
              names={['stagedPatch', 'stagedFiles', 'branch', 'recentCommits']}
              value={project.overrides.git?.commitMessageRecipe}
              profile={config.git.commitMessageRecipe}
              onSave={(value) => save('git.commitMessageRecipe', value)}
            />
            <RecipeRow
              id="project-pr-recipe"
              path="git.pullRequestRecipe"
              title="Pull request recipe"
              names={['branchPatch', 'commits', 'branch', 'base']}
              value={project.overrides.git?.pullRequestRecipe}
              profile={config.git.pullRequestRecipe}
              onSave={(value) => save('git.pullRequestRecipe', value)}
            />
          </SettingSection>
          <AdvisorSection project={project} disabled={acting} onSave={save} />
          <SettingSection
            id="project-check"
            title="Check"
            description="What mesa check runs for this project's agents"
          >
            <CheckRow value={project.overrides.check} onSave={(value) => save('check', value)} />
          </SettingSection>
          <ScriptsSection
            project={project}
            profile={config.worktrees}
            disabled={acting}
            onSave={save}
            pending={overrides.pending}
            onReview={overrides.review}
          />
          {reviewing && (
            <ApproveScriptsDialog
              project={project.name}
              scripts={reviewing}
              busy={acting}
              onCancel={overrides.cancelReview}
              onApprove={overrides.approve}
            />
          )}
        </div>
      )}
    </>
  );
}
