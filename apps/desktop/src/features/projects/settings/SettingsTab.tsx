import { counted } from '@mesa/core/browser';
import { ChevronRight, FileText, SlidersHorizontal, Sparkles } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { AutomationRulesPanel } from '@/features/automations/rules/AutomationRulesPanel';
import { useAutomations } from '@/features/automations/useAutomations';
import { InstructionsPanel } from '@/features/instructions/InstructionsPanel';
import { COMMAND_ICONS } from '@/features/search/hitIcon';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import { SkillsPanel } from '@/features/skills/SkillsPanel';
import { useCommand } from '@/lib/calls/useCommand';
import type { Leave } from '../useLeaveDocument';
import { SettingsFold } from './SettingsFold';

type Part = 'skills' | 'instructions' | 'automations';

/** How many of `rows` are the project's own, once read. */
const own = (rows: readonly { scope: string }[] | undefined, word: string) =>
  rows && counted(rows.filter((row) => row.scope === 'project').length, word);

/**
 * The project's Settings tab: its skills, its instruction files and its automations, one open at a
 * time so there is one document to save, and the way to what its mesa.yaml sets.
 */
export function SettingsTab(props: {
  project: string;
  /** Asks before an unsaved document is folded away. */
  leave: Leave;
  onDirtyChange: (dirty: boolean) => void;
  onAgentSettings: () => void;
}) {
  const { project } = props;
  const skills = useCommand('skills.list', { project });
  const files = useCommand('instructions.list', { project });
  const automations = useAutomations();
  const rules = automations.rules.data?.filter((rule) => rule.project === project).length;
  const openSettings = useOpenSettings();
  const [open, setOpen] = useState<Part>();
  const part = (id: Part) => ({
    id,
    open: open === id,
    onToggle: () => props.leave(() => setOpen(open === id ? undefined : id)),
  });
  return (
    <div data-testid="project-settings" className="max-w-4xl space-y-2">
      <SettingsFold
        {...part('skills')}
        icon={Sparkles}
        title="Skills"
        summary={own(skills.data, 'project skill')}
      >
        <SkillsPanel
          project={project}
          onDirtyChange={props.onDirtyChange}
          onAgentSettings={props.onAgentSettings}
        />
      </SettingsFold>
      <SettingsFold
        {...part('instructions')}
        icon={FileText}
        title="Instructions"
        summary={own(files.data, 'project file')}
      >
        <InstructionsPanel project={project} onDirtyChange={props.onDirtyChange} />
      </SettingsFold>
      <SettingsFold
        {...part('automations')}
        icon={COMMAND_ICONS.automations}
        title="Automations"
        summary={rules === undefined ? undefined : `${rules} on this project`}
      >
        <AutomationRulesPanel automations={automations} project={project} />
      </SettingsFold>
      {openSettings && (
        <button
          type="button"
          data-testid="project-settings-overrides"
          className="flex h-11 w-full items-center gap-3 rounded-lg border px-4 text-left hover:bg-accent/40 focus-visible:outline-2 focus-visible:outline-ring"
          onClick={() => openSettings('projects', project)}
        >
          <SlidersHorizontal aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          <span className="flex-1 font-medium text-sm">Advisor, worktrees and scripts</span>
          <Muted size="xs">Also terminal, logs, Git text and check</Muted>
          <ChevronRight aria-hidden className="size-4 shrink-0 text-muted-foreground" />
        </button>
      )}
    </div>
  );
}
