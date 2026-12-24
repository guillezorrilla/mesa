import type { FileEntry, FileStatus } from '@mesa/core';

/** How the tree shows each status: its letter, its word, and the tone of the name and the letter. */
const LOOK: Record<FileStatus, { letter?: string; word: string; tone: string }> = {
  modified: { letter: 'M', word: 'Modified', tone: 'text-state-waiting' },
  added: { letter: 'A', word: 'Added', tone: 'text-state-idle' },
  untracked: { letter: 'U', word: 'Untracked', tone: 'text-state-idle' },
  deleted: { letter: 'D', word: 'Deleted', tone: 'text-state-failed' },
  conflicted: { letter: '!', word: 'Conflicted', tone: 'text-state-failed' },
  ignored: { word: 'Ignored', tone: 'text-muted-foreground opacity-70' },
};

/** Whether all of a file's change is staged. */
export const isStaged = ({ change }: FileEntry) =>
  change !== undefined && !change.conflicted && change.workingTree === ' ';

export const statusLook = (entry: Pick<FileEntry, 'status'>) => entry.status && LOOK[entry.status];

/** A file's status in words: "Modified, staged". */
export const statusWords = (entry: FileEntry) => {
  const word = statusLook(entry)?.word;
  return word && isStaged(entry) ? `${word}, staged` : word;
};
