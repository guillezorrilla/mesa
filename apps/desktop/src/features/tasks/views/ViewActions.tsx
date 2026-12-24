import type { ProjectRow } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { ChevronDown, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { PickMenu } from '@/components/controls/PickMenu';
import type { Message } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { TRACKERS } from '@/features/tickets/tracker/trackers';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import type { ListedView } from '@/lib/client/sources/tickets';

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
  const follow = async (project: string): Promise<Message | undefined> => {
    const now = await run('tickets.tracker', { project });
    if (!now) return undefined;
    if (now.tracker && now.tracker !== view.provider)
      return {
        text: `${project} tracks work in ${TRACKERS[now.tracker].name}, and ${view.name} is a ${TRACKERS[view.provider].name} view. To follow it, open Ticket settings in Tasks, pick ${project}, click Change and choose ${TRACKERS[view.provider].name}.`,
        tone: 'alert',
      };
    if (!now.tracker && !(await run('tickets.tracker', { project, tracker: view.provider })))
      return undefined;
    if (await run('tickets.follow', { project, view: view.name })) props.onChanged();
    return undefined;
  };
  const toggle = (project: string) =>
    void act(async () => {
      if (!view.following.includes(project)) return follow(project);
      if (await run('tickets.unfollow', { project, view: view.name })) props.onChanged();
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
          {length ? `Remove, also from ${counted(length, 'project')}` : 'Remove'}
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
            {length ? `Followed by ${counted(length, 'project')}` : 'Not followed'}
            <ChevronDown aria-hidden className="text-muted-foreground" />
          </Button>
        }
      />
      <IconButton label={`Remove ${view.name}`} icon={Trash2} onClick={() => setSure(true)} />
    </span>
  );
}
