import type { CallResult } from '@mesa/core/phone';
import type { MacRead } from '../mac/tryCall';
import type { TextFile } from './useFileEdit';

export type FileRead = MacRead<CallResult<'file'>>;
export type Editing = { file: TextFile; reloadFrom?: Promise<FileRead>; error?: string };

/** Only a fresh answer to an explicit reload can close the editor. A failed read keeps old text. */
export function afterReload(
  edit: Editing,
  answer: Promise<FileRead>,
  read: FileRead,
): Editing | undefined {
  if (!edit.reloadFrom || edit.reloadFrom === answer) return edit;
  if (read.error !== undefined || !read.result)
    return { file: edit.file, error: read.error || 'Could not reload the file.' };
  return undefined;
}
