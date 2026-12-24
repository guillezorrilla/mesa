import { Copy, GitBranch, Image } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { CutStartText } from '@/components/text/CutStartText';
import { Button } from '@/components/ui/button';
import { isMarkdown } from '../isMarkdown';
import type { FileTab, FileView } from '../tabs/tab';

const EDIT = ['edit', 'Edit'] as const;
const PREVIEW = ['preview', 'Preview'] as const;
const CHANGES = ['changes', 'Changes'] as const;

/** The one line under the tabs: where the file is, how it shows, and whether it is saved. */
export function FileHeader(props: {
  tab: FileTab;
  /** The branch of the worktree the file is in, when that is not the project's own folder. */
  branch?: string;
  autosave: boolean;
  onCopyPath: () => void;
  onView: (view: FileView) => void;
  onSave: () => void;
  /** Draws an SVG open as its text again. */
  onImage: () => void;
}) {
  const { tab } = props;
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
    <div className="flex h-10 shrink-0 items-center gap-2 border-b px-3">
      <div className="flex min-w-0 flex-1 items-center gap-1">
        <CutStartText
          text={tab.path}
          testId="open-file-path"
          className="flex-initial text-muted-foreground"
        />
        <IconButton label="Copy path" icon={Copy} size="icon-xs" onClick={props.onCopyPath} />
        {tab.source && (
          <IconButton
            label="Show the image"
            icon={Image}
            size="icon-xs"
            disabled={tab.dirty}
            onClick={props.onImage}
          />
        )}
        {props.branch && (
          <span
            className="flex min-w-0 shrink-[2] items-center gap-1 text-muted-foreground text-xs"
            title={`On branch ${props.branch}`}
          >
            <GitBranch aria-hidden className="size-3.5 shrink-0" />
            <span className="truncate">{props.branch}</span>
          </span>
        )}
      </div>
      {tab.ready && (
        <SegmentedControl<FileView>
          label="Show the file as"
          options={isMarkdown(tab.path) ? [EDIT, PREVIEW, CHANGES] : [EDIT, CHANGES]}
          value={tab.view}
          onChange={props.onView}
        />
      )}
      {tab.dirty && !props.autosave && !tab.conflict ? (
        <Button type="button" size="xs" disabled={tab.saving} onClick={props.onSave}>
          Save
        </Button>
      ) : (
        <span role="status" className="min-w-12 shrink-0 text-muted-foreground text-xs">
          {state}
        </span>
      )}
    </div>
  );
}
