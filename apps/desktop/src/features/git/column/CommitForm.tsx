import { counted } from '@mesa/core/browser';
import { ArrowUp, Check, Plus, Sparkles } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { SplitButton } from '@/components/controls/SplitButton';
import { Muted } from '@/components/text/Muted';
import { DropdownMenuItem } from '@/components/ui/dropdown-menu';
import { Textarea } from '@/components/ui/textarea';
import { useSync } from '../branch/useSync';
import { ReplaceMessageDialog } from '../changes/ReplaceMessageDialog';
import { useCommitMessage } from '../changes/useCommitMessage';
import type { GitColumnState } from './useGitColumn';

/** The commit of what is staged: its message, typed or written by an agent, and the ways to commit. */
export function CommitForm(props: {
  target: { project: string; checkout?: string };
  column: GitColumnState;
}) {
  const { git, staged, unstaged, branch } = props.column;
  const { message, setMessage, generating, generate, replacing, setReplacing } = useCommitMessage(
    git.generate,
  );
  const remote = useSync(props.target, () => void git.changed());
  const busy = git.acting || remote.acting;
  const off = busy || generating || !staged.length || !message.trim();
  const commit = async () => {
    const done = await git.commit(message);
    if (done) setMessage('');
    return done;
  };
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-2 px-3 pb-3">
      <div className="relative">
        <Textarea
          aria-label="Commit message"
          rows={2}
          className="resize-none bg-background pr-10 dark:bg-background"
          value={message}
          placeholder="Commit message"
          onChange={(event) => setMessage(event.target.value)}
        />
        <IconButton
          label="Write it for me"
          icon={Sparkles}
          aria-busy={generating}
          className={
            generating ? 'absolute top-1 right-1 [&_svg]:animate-spin' : 'absolute top-1 right-1'
          }
          disabled={busy || generating || !staged.length}
          onClick={() => void generate()}
        />
      </div>
      <SplitButton
        wide
        blocked={off}
        disabled={busy}
        menuLabel="More ways to commit"
        onClick={() => void commit()}
        menu={
          <>
            <DropdownMenuItem
              disabled={off || !branch.published}
              onSelect={() =>
                void commit().then((done) => (done ? remote.sync('push') : undefined))
              }
            >
              <ArrowUp aria-hidden /> Commit and push
            </DropdownMenuItem>
            <DropdownMenuItem
              disabled={!unstaged.length}
              onSelect={() =>
                void git.changeIndex(
                  'stage',
                  unstaged.map(({ path }) => path),
                )
              }
            >
              <Plus aria-hidden /> Stage all
            </DropdownMenuItem>
          </>
        }
      >
        <Check aria-hidden /> Commit{staged.length > 0 && ` ${counted(staged.length, 'file')}`}
      </SplitButton>
      {!staged.length && unstaged.length > 0 && (
        <Muted size="xs">Stage a file first with its plus.</Muted>
      )}
      {replacing !== undefined && (
        <ReplaceMessageDialog
          words="commit message"
          onReplace={() => {
            setMessage(replacing);
            setReplacing(undefined);
          }}
          onCancel={() => setReplacing(undefined)}
        />
      )}
    </div>
  );
}
