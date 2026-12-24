import { CountPill } from '@/components/figures/CountPill';
import type { ProjectTab } from '@/lib/window/workspaceView';

const TABS: readonly ProjectTab[] = ['overview', 'import', 'tickets', 'git', 'files', 'settings'];

/** The project screen's tabs, with the Git tab's change count. */
export function ProjectTabBar(props: {
  project: string;
  tab: ProjectTab;
  gitChanges: number;
  onTab: (tab: ProjectTab) => void;
}) {
  return (
    // Scrolls sideways when the tabs do not fit; the rule is an inset shadow so the scroll box
    // does not clip the current tab's underline.
    <nav
      aria-label={`${props.project} tabs`}
      className="flex gap-4 overflow-x-auto shadow-[inset_0_-1px_0_var(--border)] [scrollbar-width:thin]"
    >
      {TABS.map((name) => (
        <button
          key={name}
          type="button"
          aria-current={props.tab === name ? 'page' : undefined}
          className="shrink-0 whitespace-nowrap border-b-2 border-transparent px-1 pb-2 text-sm capitalize text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring aria-[current=page]:border-state-working aria-[current=page]:text-foreground"
          onClick={() => props.onTab(name)}
        >
          {name === 'import' ? 'Context' : name}
          {name === 'git' && props.gitChanges > 0 && (
            <CountPill
              count={props.gitChanges}
              className="ml-1.5 inline-flex size-5 items-center justify-center bg-state-idle px-0 text-[11px] font-medium text-background"
            />
          )}
        </button>
      ))}
    </nav>
  );
}
