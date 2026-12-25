import type { PrDetail } from '@mesa/core';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import type { DiffFile } from '@/features/git/diff/diffFiles';
import type { useDiffLook } from '@/features/git/diff/look/useDiffLook';
import { DiffStack } from '@/features/git/diff/stack/DiffStack';
import type { DiffStackState } from '@/features/git/diff/stack/useDiffStack';
import type { CommandState } from '@/lib/calls/useCommand';
import type { PrNotes } from '../usePrNotes';
import { WholeFile } from '../wholeFile/WholeFile';
import type { PrWriting } from '../writing/usePrWriting';
import { ThreadedFile } from './ThreadedFile';
import type { ChangesView } from './usePrChanges';

/** The changes as one diff with every comment on its line, and a file opened whole over them. */
export function ChangesPane(props: {
  pr: PrDetail;
  view: ChangesView;
  diff: Pick<CommandState<unknown>, 'data' | 'error' | 'refresh'>;
  stack: DiffStackState;
  notes: PrNotes;
  writing: PrWriting;
  /** Shows all the changes, at that file. */
  onAll: (path: string) => void;
  look: ReturnType<typeof useDiffLook>['look'];
  /** The file shown whole. */
  whole?: DiffFile;
  onWhole: (file: DiffFile | undefined) => void;
}) {
  const { pr, diff, stack, notes, writing, whole } = props;
  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      {stack.files.length > 0 ? (
        // Still there under a whole file, so the reader comes back to the same line.
        <div inert={Boolean(whole)} className="flex min-h-0 flex-1">
          <DiffStack
            stack={stack}
            // The patch is the provider's own, read once: neither of these can ask for another.
            look={{ ...props.look, collapse: true, ignoreSpace: false }}
            layout="inline"
            onOpenFile={props.onWhole}
            renderFile={(section) => (
              <ThreadedFile
                section={section}
                notes={notes.on(section.file.path, props.view === 'since')}
                writing={writing}
                onAll={props.view === 'since' ? () => props.onAll(section.file.path) : undefined}
              />
            )}
          />
        </div>
      ) : diff.error ? (
        <CenteredState
          alert
          message={`Could not read the changes: ${diff.error.message}`}
          action={
            <Button size="sm" variant="outline" onClick={() => void diff.refresh()}>
              Try again
            </Button>
          }
        />
      ) : (
        <CenteredState
          message={
            !diff.data
              ? 'Reading the changes...'
              : props.view === 'since'
                ? 'The changes are as you reviewed them.'
                : pr.files.length
                  ? 'No diff to show for these files.'
                  : 'No changed files.'
          }
        />
      )}
      {whole && (
        <WholeFile
          key={whole.key}
          pr={pr}
          file={whole}
          onComment={(line) => writing.comment(whole.path, { side: 'new', from: line, to: line })}
          onClose={() => props.onWhole(undefined)}
        >
          {writing.comments
            .filter(({ path, side }) => path === whole.path && side === 'new')
            .map((comment) => notes.commentField(comment))}
        </WholeFile>
      )}
    </div>
  );
}
