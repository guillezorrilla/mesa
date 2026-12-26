import { Copy, FileText, GitBranch, Globe, ListTree, Pencil } from 'lucide-react';
import type { Ref } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { CutStartText } from '@/components/text/CutStartText';
import { Button } from '@/components/ui/button';
import { BlameLine } from '@/features/git/blame/BlameLine';
import { cn } from '@/lib/utils';
import { DRAWN_NAMES, drawnAs } from '../drawnAs';
import { isHtml } from '../isHtml';
import type { FileTab, FileView } from '../tabs/tab';

const CHANGES = ['changes', 'Changes'] as const;
const TEXT = [['edit', 'Edit'], CHANGES] as const;

/** The one line under the tabs: where the file is, how it shows, and whether it is saved. */
export function FileHeader(props: {
  tab: FileTab;
  /** The branch of the worktree the file is in, when that is not the project's own folder. */
  branch?: string;
  project: string;
  /** The line the source's cursor is on. */
  line: number;
  autosave: boolean;
  onCopyPath: () => void;
  onView: (view: FileView) => void;
  onSave: () => void;
  /** Takes the place of the controls the file's viewer has. */
  controls: Ref<HTMLElement>;
  /** Whether the headings show beside a Markdown file's text. */
  outline: boolean;
  onOutline: () => void;
  onCopyAll: () => void;
  /** Edits the source at the place the rendered text is at. */
  onEdit: () => void;
  /** Shows an HTML file as its page, where there is a browser beside it. */
  onPreview?: () => void;
}) {
  const { tab, controls } = props;
  const drawn = drawnAs(tab.path);
  const blamed = tab.ready && tab.view === 'edit' && !tab.dirty;
  const state = tab.readOnly
    ? 'Read only'
    : tab.saving
      ? 'Saving'
      : tab.dirty
        ? 'Not saved'
        : tab.ready
          ? 'Saved'
          : '';
  return (
    <div className="@container shrink-0 border-b px-3">
      {/* Too narrow for the path and the controls, these go under it. */}
      <div className="flex min-h-10 flex-wrap items-center gap-x-2">
        <div className="flex min-w-0 flex-[1_1_8rem] items-center gap-1">
          <CutStartText
            text={tab.path}
            testId="open-file-path"
            // What stands beside the path is cut first, and keeps some room beside a long one.
            className={cn(
              'text-muted-foreground',
              props.branch || blamed ? 'max-w-3/5 flex-none' : 'flex-initial',
            )}
          />
          <IconButton label="Copy path" icon={Copy} size="icon-xs" onClick={props.onCopyPath} />
          {props.branch && (
            <span
              className="flex min-w-0 shrink-[2] items-center gap-1 text-muted-foreground text-xs"
              title={`On branch ${props.branch}`}
            >
              <GitBranch aria-hidden className="size-3.5 shrink-0" />
              <span className="truncate">{props.branch}</span>
            </span>
          )}
          {/* The lines on disk: with edits not saved they are others. */}
          {blamed && (
            <BlameLine
              key={`${tab.id}:${tab.revision}:${tab.head}`}
              project={props.project}
              checkout={tab.checkout}
              path={tab.path}
              line={props.line}
            />
          )}
        </div>
        <div className="ml-auto flex min-w-0 flex-wrap items-center justify-end gap-x-2 gap-y-1 py-1">
          {props.onPreview && isHtml(tab.path) && (
            <IconButton label="Open preview" icon={Globe} onClick={props.onPreview} />
          )}
          <span ref={controls} className="flex shrink-0 items-center gap-0.5 empty:hidden" />
          {tab.ready && tab.view === 'rendered' && drawn === 'markdown' && (
            <span className="flex shrink-0 items-center">
              <IconButton
                label="Outline"
                icon={ListTree}
                active={props.outline}
                onClick={props.onOutline}
              />
              <IconButton label="Copy all" icon={FileText} onClick={props.onCopyAll} />
              <IconButton label="Edit" icon={Pencil} onClick={props.onEdit} />
            </span>
          )}
          {tab.ready && (
            <SegmentedControl<FileView>
              label="Show the file as"
              options={
                drawn ? [['rendered', DRAWN_NAMES[drawn]], ['edit', 'Source'], CHANGES] : TEXT
              }
              value={tab.view}
              onChange={props.onView}
            />
          )}
          {tab.dirty && !props.autosave && !tab.conflict ? (
            <Button type="button" size="xs" disabled={tab.saving} onClick={props.onSave}>
              Save
            </Button>
          ) : (
            <span
              role="status"
              className={cn(
                'min-w-12 shrink-0 text-muted-foreground text-xs',
                state === 'Saved' && '@max-md:sr-only',
                !state && 'hidden',
              )}
            >
              {state}
            </span>
          )}
        </div>
      </div>
    </div>
  );
}
