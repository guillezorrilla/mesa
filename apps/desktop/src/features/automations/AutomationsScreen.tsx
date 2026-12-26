import { useProjectFilter } from '@/features/projects/filter/useProjectFilter';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { AutomationRulesPanel } from './rules/AutomationRulesPanel';
import { useAutomations } from './useAutomations';

export function AutomationsScreen(props: { opened?: { project?: string } }) {
  const [project, setProject] = useProjectFilter(props.opened);
  const automations = useAutomations();
  useSessionEvents(automations.refresh);
  return (
    <section data-testid="automations-screen" className="@container/workspace">
      <AutomationRulesPanel
        automations={automations}
        project={project || undefined}
        workspace={{ onProject: setProject }}
      />
    </section>
  );
}
