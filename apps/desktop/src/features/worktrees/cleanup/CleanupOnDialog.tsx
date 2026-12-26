import { counted, formatBytes } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ReadingBar } from '@/components/status/ReadingBar';
import { totalBytes } from '../finished/totals';
import { UnreadNote } from '../finished/UnreadNote';
import { CleanupProject } from './CleanupProject';
import { useSweepPreview } from './useSweepPreview';

/**
 * What turning on "Remove finished worktrees by itself" after `days` removes now, by project, each
 * with Pin and keep, which pins at once; only `project`'s when given. Nothing is turned on before it
 * has been read.
 */
export function CleanupOnDialog(props: {
  days: number;
  project?: string;
  busy: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const { days } = props;
  const { found, error, pinned, toggle } = useSweepPreview(days, props.project);
  const projects = (found?.projects ?? []).filter((each) => each.rows.length > 0);
  const going = projects.flatMap((each) => each.rows).filter((row) => !pinned.has(row.path));
  const unknown = (found?.projects ?? []).reduce((sum, each) => sum + each.unknown, 0);
  const unread = found?.errors ?? [];
  return (
    <ActionDialog
      testId="cleanup-on"
      size={projects.length > 0 ? 'medium' : 'small'}
      title={`Remove finished worktrees after ${counted(days, 'day')}?`}
      description={
        found === undefined
          ? 'Looking for what it would remove now.'
          : going.length > 0
            ? `Mesa removes ${going.length === 1 ? 'this one' : `these ${going.length}`} within the hour, with merged branches and ignored files, and later ones as they finish.${props.project ? ' One opened in the last day waits a day.' : ''}`
            : 'Nothing would go now. Mesa removes later ones, with merged branches and ignored files, as they finish.'
      }
      note={going.length > 0 && `Frees ${formatBytes(totalBytes(going))} now`}
      submit={{
        label: 'Turn on',
        testId: 'cleanup-on-confirm',
        disabled: found === undefined || props.busy,
      }}
      onSubmit={props.onConfirm}
      onCancel={props.onCancel}
    >
      {found === undefined && !error && <ReadingBar label="Looking for finished worktrees" />}
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      {projects.map(({ project, rows }) => (
        <CleanupProject
          key={project}
          project={project}
          rows={rows}
          pinned={pinned}
          onPin={(path) => void toggle(project, path)}
        />
      ))}
      {unknown + unread.length > 0 && (
        <UnreadNote>
          {[
            ...(unknown > 0 ? [`${counted(unknown, 'worktree')} could not be read and stays`] : []),
            ...unread.map((each) => `${each.project} could not be read: ${each.message}`),
          ].join('. ')}
        </UnreadNote>
      )}
    </ActionDialog>
  );
}
