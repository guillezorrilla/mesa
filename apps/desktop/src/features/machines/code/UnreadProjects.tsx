import type { CodeHost, CodeProject } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { whyOf } from './codeWords';

/** The projects that no account of a host can read, each with why and the one thing to do. The others need no word. */
export function UnreadProjects(props: {
  host: CodeHost;
  machine: string;
  projects: CodeProject[];
  /** Signs in to another account. */
  onAdd?: (() => void) | undefined;
  onLook: () => void;
}) {
  const { host, machine, projects, onAdd, onLook } = props;
  if (projects.length === 0) return null;
  return (
    <ul aria-label={`Projects that cannot reach ${host.name}`} className="space-y-2">
      {projects.map((project) => {
        const [label, press] =
          project.why === 'no-access' && onAdd
            ? ['Add another account', onAdd]
            : ['Check again', onLook];
        return (
          <li key={project.name} className="flex items-center justify-between gap-3">
            <div className="min-w-0">
              <p className="break-words text-sm">{project.name}</p>
              <Muted size="xs" className="break-words">
                {whyOf(project, host.name, machine)}
              </Muted>
            </div>
            <Button
              size="sm"
              variant="outline"
              className="shrink-0"
              aria-label={`${label} for ${project.name}`}
              onClick={press}
            >
              {label}
            </Button>
          </li>
        );
      })}
    </ul>
  );
}
