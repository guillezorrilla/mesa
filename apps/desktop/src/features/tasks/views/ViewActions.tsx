import type { ProjectRow } from '@mesa/core';
import { ChevronDown, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { PickMenu } from '@/components/controls/PickMenu';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import type { ListedView } from '@/lib/client/sources/tickets';

const projectsIn = (n: number) => `${n} project${n === 1 ? '' : 's'}`;

/** Which projects follow a saved view, each a tick to change, and Remove, which asks once more. */
export function ViewActions(props: {
  view: ListedView;
  projects: readonly ProjectRow[];
  onChanged: () => void;
  onRemoved: () => void;
}) {
  const { view } = props;
  const run = useRun();
  const { acting, act } = useAct();
  const [sure, setSure] = useState(false);
  const { length } = view.following;
  /** Follows the view in `project`, which tracks work in the view's tracker from then on if in none. */
  const follow = async (project: string) => {
    const now = await run('tickets.tracker', { project });
    if (!now) return undefined;
    if (!now.tracker && !(await run('tickets.tracker', { project, tracker: view.provider })))
      return undefined;
    return run('tickets.follow', { project, view: view.name });
  };
  const toggle = (project: string) =>
    void act(async () => {
      const done = view.following.includes(project)
        ? await run('tickets.unfollow', { project, view: view.name })
        : await follow(project);
      if (done) props.onChanged();
      return undefined;
    });
  const remove = () =>
    void act(async () => {
      if (await run('tickets.viewsRemove', { name: view.name })) props.onRemoved();
      return undefined;
    });
  if (sure)
    return (
      <span className="flex shrink-0 gap-1.5">
        <Button variant="ghost" size="sm" onClick={() => setSure(false)}>
          Keep
        </Button>
        <Button variant="destructive" size="sm" disabled={acting} onClick={remove}>
          {length ? `Remove, also from ${projectsIn(length)}` : 'Remove'}
        </Button>
      </span>
    );
  return (
    <span className="flex shrink-0 items-center gap-1">
      <PickMenu
        multiple
        label={`Projects that follow ${view.name}`}
        search="Search projects"
        empty="No project matches."
        items={props.projects.map(({ name }) => ({ value: name, name }))}
        picked={view.following}
        onPick={toggle}
        trigger={
          <Button variant="outline" size="sm" disabled={acting}>
            {length ? `Followed by ${projectsIn(length)}` : 'Not followed'}
            <ChevronDown aria-hidden className="text-muted-foreground" />
          </Button>
        }
      />
      <IconButton label={`Remove ${view.name}`} icon={Trash2} onClick={() => setSure(true)} />
    </span>
  );
}
