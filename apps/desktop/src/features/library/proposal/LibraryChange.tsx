import type { LibraryFileChange } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';

const ROW = {
  context: ['', ''],
  add: ['+', 'bg-state-idle/10'],
  del: ['-', 'bg-destructive/10'],
  note: ['', 'text-muted-foreground italic'],
} as const;
const SAID = { add: 'Put in: ', del: 'Taken out: ', context: '', note: '' } as const;
const KIND = { new: 'new file', gone: 'file removed', changed: '' } as const;

/** Every line a change of a company Skill brings, whole, as a person must read it before it is sent. */
export function LibraryChange({ files }: { files: LibraryFileChange[] }) {
  if (files.length === 0) return <Muted>It is the library's text, word for word.</Muted>;
  return (
    <div className="space-y-3" data-testid="library-change">
      {files.map((file) => (
        <section key={file.path} aria-label={file.path} className="rounded-lg border bg-card">
          <h4 className="border-b px-3 py-2 font-mono text-xs">
            {file.path}
            {KIND[file.kind] && <span className="text-muted-foreground">, {KIND[file.kind]}</span>}
          </h4>
          {file.program !== file.wasProgram && (
            <p className="px-3 py-2 text-xs text-state-waiting">
              {file.program ? 'It can be run as a program now.' : 'It can no longer be run.'}
            </p>
          )}
          {file.rows ? (
            <ol className="overflow-x-auto py-1 font-mono text-xs">
              {file.rows.map((row, at) => (
                <li
                  // biome-ignore lint/suspicious/noArrayIndexKey: the rows of one read never move.
                  key={at}
                  className={cn(
                    'flex gap-2 whitespace-pre-wrap break-words px-3',
                    ROW[row.kind][1],
                  )}
                >
                  <span aria-hidden className="w-2 shrink-0 select-none text-muted-foreground">
                    {ROW[row.kind][0]}
                  </span>
                  <span className={cn('min-w-0 flex-1', row.hidden && 'text-state-waiting')}>
                    <span className="sr-only">{SAID[row.kind]}</span>
                    {row.text || ' '}
                  </span>
                </li>
              ))}
            </ol>
          ) : (
            <Muted size="xs" className="px-3 py-2">
              Not a text, {file.bytes} bytes.
            </Muted>
          )}
        </section>
      ))}
    </div>
  );
}
