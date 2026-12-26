import { shortAgo } from '@mesa/core/browser';
import { useNow } from '@/lib/time/useNow';
import { type FileAt, useBlame } from './useBlame';
import { useShowGit } from './useShowGit';

/** Who last changed `line` of a file, when and why; a click shows that commit in the Git tab. */
export function BlameLine({ line, ...file }: FileAt & { line: number }) {
  const { data, busy, error } = useBlame(file);
  const show = useShowGit(file.project);
  const now = useNow();
  // While it is read again, what is there is of the text or the commit before.
  const ranges = busy || error ? undefined : data?.ranges;
  const range = ranges?.find((each) => each.line <= line && line <= each.end);
  if (!range) return null;
  const { commit } = range;
  const look = 'min-w-0 shrink-[4] truncate text-muted-foreground text-xs @max-md:hidden';
  if (!commit) return <span className={look}>Not committed yet</span>;
  const text = `${commit.author}, ${shortAgo(commit.authoredAt, now)}: ${commit.subject}`;
  return (
    <button
      type="button"
      title={`${text}\nShow commit ${commit.oid.slice(0, 7)}`}
      className={`${look} rounded-sm outline-none hover:text-foreground hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/80`}
      onClick={() => show?.({ checkout: file.checkout, commit: { ...commit, refs: [] } })}
    >
      {text}
    </button>
  );
}
