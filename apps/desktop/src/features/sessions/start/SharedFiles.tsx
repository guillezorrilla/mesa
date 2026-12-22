import type { SharedSummary } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { FileDiff } from 'lucide-react';
import { CappedList } from '@/components/CappedList';
import { CutStartText } from '@/components/CutStartText';
import { cn } from '@/lib/utils';
import { LineCounts } from '../share/LineCounts';
import { ShareFact } from '../share/ShareFact';

/** The files a share changed, another person's words; those of `misfits` are different here. */
export function SharedFiles(props: { files: SharedSummary['files']; misfits: string[] }) {
  const { files, misfits } = props;
  const sum = (key: 'added' | 'removed') => files.reduce((all, file) => all + file[key], 0);
  if (!files.length) return <ShareFact icon={FileDiff} title="No changes in it" />;
  return (
    <ShareFact
      top
      icon={FileDiff}
      title={
        <>
          {counted(files.length, 'file')} changed{' '}
          <span className="ml-1 text-xs">
            <LineCounts added={sum('added')} removed={sum('removed')} />
          </span>
        </>
      }
    >
      <CappedList
        items={files}
        cap={5}
        noun="files"
        className="mt-1.5 grid grid-cols-[minmax(0,1fr)] gap-1 font-mono text-xs"
        buttonClassName="mt-1 h-6 w-auto px-0 text-foreground hover:bg-transparent hover:underline"
        render={(file) => {
          const differs = file.path !== null && misfits.includes(file.path);
          return (
            <li
              key={file.path}
              className={cn('flex justify-between gap-3', differs && 'text-state-waiting')}
            >
              <CutStartText
                text={file.path ?? 'a file with no name'}
                className={differs ? undefined : 'text-muted-foreground'}
              />
              {differs ? (
                <span className="shrink-0">changed here</span>
              ) : file.leftOut ? (
                <span className="shrink-0 text-muted-foreground">not in the share</span>
              ) : (
                <LineCounts {...file} />
              )}
            </li>
          );
        }}
      />
    </ShareFact>
  );
}
