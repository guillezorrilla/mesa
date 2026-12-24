import type { ProjectRow } from '@mesa/core';
import { ChevronRight, Folder } from 'lucide-react';
import { MenuRow } from '@/components/controls/MenuRow';
import { PageHeader } from '@/components/layout/PageHeader';
import { Muted } from '@/components/text/Muted';

/** The Tasks screen: each visible project, which opens its Tickets tab. */
export function TasksScreen(props: {
  projects: readonly ProjectRow[];
  onProject: (name: string) => void;
}) {
  const projects = props.projects.filter((project) => !project.hidden);
  return (
    <section data-testid="tasks-screen" className="max-w-xl">
      <PageHeader title="Tasks" description="Pick a project to see its tickets." />
      {projects.length === 0 && <Muted>No visible projects</Muted>}
      <ul aria-label="Projects">
        {projects.map((project) => (
          <li key={project.name}>
            <MenuRow data-testid="tasks-project" onClick={() => props.onProject(project.name)}>
              <Folder aria-hidden className="text-muted-foreground" />
              <span className="truncate">{project.label}</span>
              <ChevronRight aria-hidden className="ml-auto text-muted-foreground" />
            </MenuRow>
          </li>
        ))}
      </ul>
    </section>
  );
}
