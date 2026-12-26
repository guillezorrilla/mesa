import type { ProjectRow } from '@mesa/core';
import {
  ArrowDown,
  ArrowUp,
  BookOpen,
  FolderInput,
  Library,
  type LucideIcon,
  Settings,
  TerminalSquare,
} from 'lucide-react';
import { useState } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useSignInContext } from '@/features/organization/useSignIn';
import { COMMAND_ICONS } from '@/features/search/hitIcon';
import type { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { useNavigate } from '@/lib/window/useNavigate';

export type ProjectAction = {
  label: string;
  icon?: LucideIcon;
  onSelect: () => void;
  disabled?: boolean | undefined;
  destructive?: boolean;
};

/**
 * A project's own actions, for ProjectActionItems to list in any menu: `places`, a terminal session,
 * its context, its settings and the screens narrowed to it, then `actions`, rename its label, pin,
 * hide, reorder, move or unregister it; and the dialog the one it chose opens, for
 * ProjectActionDialog to show.
 */
export function useProjectActions(props: {
  project: ProjectRow;
  /** One action at a time, shared with the caller's other actions. */
  acting: boolean;
  act: ReturnType<typeof useAct>['act'];
  onChanged: () => void;
  onUnregistered: () => void;
  /** Starts a plain terminal session in it, where the menu offers that. */
  onTerminal?: (() => void) | undefined;
}) {
  const { project, acting, act } = props;
  const [dialog, setDialog] = useState<'label' | 'move' | 'unregister'>();
  const run = useRun();
  const update = (patch: {
    label?: string;
    pinned?: boolean;
    hidden?: boolean;
    move?: 'up' | 'down';
  }) =>
    act(async () => {
      const changed = await run('projects.update', { name: project.name, ...patch });
      if (!changed) return undefined;
      setDialog(undefined);
      props.onChanged();
      return warningOf(changed);
    });
  const unregister = () =>
    act(async () => {
      const removed = await run('projects.unregister', { name: project.name });
      if (!removed) return undefined;
      setDialog(undefined);
      props.onUnregistered();
      return warningOf(removed);
    });
  const navigate = useNavigate();
  const signIn = useSignInContext();
  const { live } = usePlace();
  const { name } = project;
  const places: ProjectAction[] = navigate
    ? [
        ...(props.onTerminal
          ? [
              {
                label: 'New terminal session',
                icon: TerminalSquare,
                disabled: signIn?.locked || !live,
                onSelect: props.onTerminal,
              },
            ]
          : []),
        {
          label: 'Add context',
          icon: BookOpen,
          onSelect: () => navigate({ kind: 'project', name, tab: 'import' }),
        },
        {
          label: 'Reviews',
          icon: COMMAND_ICONS.reviews,
          onSelect: () => navigate({ kind: 'reviews', project: name }),
        },
        {
          label: 'Vault',
          icon: Library,
          onSelect: () => navigate({ kind: 'vault', project: name }),
        },
        {
          label: 'Automations',
          icon: COMMAND_ICONS.automations,
          onSelect: () => navigate({ kind: 'automations', project: name }),
        },
        {
          label: 'Project settings',
          icon: Settings,
          onSelect: () => navigate({ kind: 'project', name, tab: 'settings' }),
        },
      ]
    : [];
  const actions: ProjectAction[] = [
    { label: 'Rename display label', onSelect: () => setDialog('label') },
    {
      label: `${project.pinned ? 'Unpin' : 'Pin'} project`,
      disabled: acting,
      onSelect: () => void update({ pinned: !project.pinned }),
    },
    {
      label: `${project.hidden ? 'Show' : 'Hide'} project`,
      disabled: acting,
      onSelect: () => void update({ hidden: !project.hidden }),
    },
    {
      label: 'Move up',
      icon: ArrowUp,
      disabled: acting,
      onSelect: () => void update({ move: 'up' }),
    },
    {
      label: 'Move down',
      icon: ArrowDown,
      disabled: acting,
      onSelect: () => void update({ move: 'down' }),
    },
    {
      label: 'Move to another profile',
      icon: FolderInput,
      onSelect: () => setDialog('move'),
    },
    { label: 'Unregister project', destructive: true, onSelect: () => setDialog('unregister') },
  ];
  return {
    places,
    actions,
    dialog,
    busy: acting,
    rename: (label: string) => void update({ label }),
    unregister: () => void unregister(),
    removed: props.onUnregistered,
    close: () => setDialog(undefined),
  };
}
