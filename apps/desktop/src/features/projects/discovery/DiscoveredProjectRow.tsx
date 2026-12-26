import type { ReactNode } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';

/**
 * A found folder that can be registered as a project: its name, path, any error, `detail` below
 * them, and `verb` (Import, Register) as its button, or `tick` as a checkbox in its place, or the
 * past tense as a badge once registered.
 */
export function DiscoveredProjectRow(props: {
  project: { name: string; path: string; registered: boolean; error?: string };
  verb: 'Import' | 'Register';
  detail?: ReactNode;
  disabled: boolean;
  onRegister?: () => void;
  tick?: { checked: boolean; onChange: (checked: boolean) => void };
}) {
  const { project, tick } = props;
  return (
    <div
      data-testid="discovered-project"
      className="flex items-center gap-3 rounded-md border p-3 text-sm"
    >
      <div className="min-w-0 flex-1">
        <div className="font-medium">{project.name}</div>
        <div className="truncate font-mono text-muted-foreground text-xs" title={project.path}>
          {project.path}
        </div>
        {props.detail}
        {project.error && <ErrorLine className="text-xs">{project.error}</ErrorLine>}
      </div>
      {project.registered ? (
        <Badge variant="secondary">{props.verb}ed</Badge>
      ) : tick ? (
        <Checkbox
          data-testid="discovery-tick"
          aria-label={`Add ${project.name}`}
          checked={tick.checked}
          disabled={props.disabled || Boolean(project.error)}
          onCheckedChange={(checked) => tick.onChange(checked === true)}
        />
      ) : (
        <Button
          size="sm"
          variant="outline"
          disabled={props.disabled || Boolean(project.error)}
          onClick={props.onRegister}
        >
          {props.verb}
        </Button>
      )}
    </div>
  );
}
