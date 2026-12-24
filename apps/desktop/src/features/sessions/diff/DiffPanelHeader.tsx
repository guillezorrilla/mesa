import { GitBranch } from 'lucide-react';
import { DiffBasePicker } from '@/features/git/branch/DiffBasePicker';
import { DiffViewMenu } from '@/features/git/diff/look/DiffViewMenu';
import { DiffSteps } from '@/features/git/diff/stack/DiffSteps';
import { ListToggle } from '@/features/git/diff/stack/ListToggles';
import { SendNotesMenu } from './SendNotesMenu';
import type { DiffPanelState } from './useDiffPanel';

/** The bar over a session's changes: the branch and what it is compared with, the ways through the diff, and Send notes. */
export function DiffPanelHeader(props: {
  panel: DiffPanelState;
  project: string;
  checkout?: string | undefined;
  layout: 'inline' | 'side-by-side';
}) {
  const { panel } = props;
  const { notes, stack } = panel;
  const { current } = stack;
  return (
    <header className="flex shrink-0 flex-wrap items-center gap-x-2 gap-y-1 border-b px-3 py-1.5">
      <p className="flex min-w-0 flex-1 basis-40 items-center gap-1.5 text-sm">
        <GitBranch aria-hidden className="size-4 shrink-0 text-state-working" />
        <span className="truncate font-mono text-xs font-medium" title={panel.label}>
          {panel.label}
        </span>
        {panel.base && (
          <span className="shrink-0 text-xs text-muted-foreground">
            since{' '}
            <DiffBasePicker
              project={props.project}
              checkout={props.checkout}
              base={panel.base}
              onPick={panel.setBase}
            />
          </span>
        )}
      </p>
      <div className="ml-auto flex items-center gap-1">
        <DiffSteps stack={stack} />
        <ListToggle stack={stack} />
        <DiffViewMenu
          look={panel.look}
          layout={props.layout}
          onChange={panel.changeLook}
          onRefresh={panel.refresh}
        />
        <SendNotesMenu
          count={notes.toSend()}
          fileCount={current ? notes.toSend(current.path) : 0}
          busy={notes.acting}
          recipients={notes.recipients}
          onSend={({ to, onlyFile }) =>
            void notes.send({
              ...(to ? { to } : {}),
              ...(onlyFile && current ? { path: current.path } : {}),
            })
          }
        />
      </div>
    </header>
  );
}
