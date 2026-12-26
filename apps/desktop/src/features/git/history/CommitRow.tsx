import type { GitGraphCommit } from '@mesa/core';
import { shortAgo } from '@mesa/core/browser';
import { Ellipsis } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import { type CommitMenu, CommitMenuItems } from './actions/CommitMenuItems';
import { branchRefs } from './branchRefs';

/** One commit in the list: its branches, subject, author, age and hash, with its actions in a menu. */
export function CommitRow(props: {
  commit: GitGraphCommit;
  current: boolean;
  now: number;
  /** Its lane's colour. */
  color: string;
  /** Room for the lanes, in pixels. */
  indent: number;
  menu: CommitMenu;
  onShow: (commit: GitGraphCommit) => void;
}) {
  const { commit, current, color, menu } = props;
  const names = branchRefs(commit.refs);
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div
          className={cn(
            'group @container flex h-9 items-center pr-1 hover:bg-accent/50',
            current && 'bg-picked hover:bg-picked',
          )}
        >
          <button
            type="button"
            aria-current={current || undefined}
            title={`${commit.subject}\n${commit.author}, ${new Date(commit.authoredAt).toLocaleString()}`}
            className="flex h-full min-w-0 flex-1 items-center gap-2 text-left"
            style={{ paddingLeft: props.indent }}
            onClick={() => props.onShow(commit)}
          >
            {names.slice(0, 2).map((name) => (
              <span
                key={name}
                className="max-w-32 shrink-0 truncate rounded px-1.5 py-0.5 text-[11px] font-medium"
                style={{
                  color: `color-mix(in oklab, ${color} 65%, var(--foreground))`,
                  backgroundColor: `color-mix(in oklab, ${color} 18%, transparent)`,
                }}
              >
                {name}
              </span>
            ))}
            {names.length > 2 && (
              <span className="shrink-0 text-[11px] text-muted-foreground">
                +{names.length - 2}
              </span>
            )}
            <span className="min-w-0 flex-1 truncate text-sm">{commit.subject}</span>
            <span className="max-w-28 shrink-0 truncate text-xs text-muted-foreground @max-md:hidden">
              {commit.author}
            </span>
            <span className="w-8 shrink-0 text-right text-xs text-muted-foreground">
              {shortAgo(commit.authoredAt, props.now)}
            </span>
            <span className="shrink-0 font-mono text-xs text-muted-foreground @max-sm:hidden">
              {commit.oid.slice(0, 7)}
            </span>
          </button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <IconButton
                label={`Actions on ${commit.oid.slice(0, 7)}`}
                icon={Ellipsis}
                size="icon-xs"
              />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <CommitMenuItems commit={commit} menu={menu} Item={DropdownMenuItem} />
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        <CommitMenuItems commit={commit} menu={menu} Item={ContextMenuItem} />
      </ContextMenuContent>
    </ContextMenu>
  );
}
