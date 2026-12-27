import { Suspense } from 'react';
import { BusyLine } from '@/components/BusyLine';
import { Screen } from '@/components/Screen';
import { useMacRead } from '../mac/useMacRead';
import { FileTitle } from './FileTitle';
import { FileView } from './FileView';

/** One file of a session's worktree, to read, and to edit when it is text. */
export function FileScreen({ id, path }: { id: string; path: string }) {
  const { answer, again } = useMacRead({ method: 'file', id, path });
  return (
    <Suspense
      fallback={
        <Screen>
          <FileTitle path={path} />
          <BusyLine label="Reading the file..." />
        </Screen>
      }
    >
      <FileView id={id} path={path} file={answer} onReload={again} />
    </Suspense>
  );
}
