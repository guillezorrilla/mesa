import { useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { ProjectTicks } from '@/features/sessions/fields/ProjectTicks';

/** The other projects a new bot works on, behind a button as most have one. */
export function MoreProjects(props: {
  /** Its main one. */
  project: string;
  projects: readonly string[];
  others: readonly string[];
  onOthers: (others: string[]) => void;
}) {
  const { others } = props;
  const rest = props.projects.filter((name) => name !== props.project);
  const [open, setOpen] = useState(others.length > 0);
  if (!rest.length) return null;
  if (!open)
    return (
      <Button type="button" variant="outline" size="sm" onClick={() => setOpen(true)}>
        Add other projects
      </Button>
    );
  return (
    <section aria-label="Other projects" className="space-y-2">
      <h3 className="font-semibold text-sm">Also works on</h3>
      <ProjectTicks
        id="new-bot-others"
        label="Other projects"
        projects={rest}
        chosen={others}
        onChange={props.onOthers}
      />
      {others.length > 0 && (
        <Muted size="xs">
          Mesa keeps it to these projects: no workers, rules or ticket changes in any other. Change
          that in its settings.
        </Muted>
      )}
    </section>
  );
}
