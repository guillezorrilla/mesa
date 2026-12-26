import type { ChangedFile } from '@mesa/core/phone';

// What VoiceOver says for a changed file's row and its viewed check.

/** Whether a file has counts to show: a binary one, or one the host leaves out, has none. */
export const isCounted = (file: ChangedFile) => file.added + file.removed > 0;

/** How VoiceOver reads a changed file's row: its path, its counts, and whether it was viewed. */
export const changedFileLabel = (file: ChangedFile, viewed: boolean) => {
  const counts = isCounted(file) ? `, ${file.added} added, ${file.removed} removed` : '';
  return `${file.path}${counts}${viewed ? ', viewed' : ''}`;
};

/** The viewed check's action: marking the file viewed, or not viewed again. */
export const viewedToggleLabel = (path: string, viewed: boolean) =>
  viewed ? `Mark ${path} not viewed` : `Mark ${path} viewed`;
