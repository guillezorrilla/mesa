import type { WorkspaceFile } from '@mesa/core';
import type { RefObject } from 'react';
import { type Monaco, modelOf, type TextModel, type ViewState } from '../editor/monaco/loadMonaco';
import { followEdit, type LineEndings, readEndings, textWithEndings } from './lineEndings';
import { replaceText } from './replaceText';

/** What outlives a tab's drawing: its text with its undo, its cursor and its scroll. */
export type FileBuffer = {
  monaco: Monaco;
  model: TextModel;
  view: RefObject<ViewState | null>;
  /** The line its rendered text was scrolled to, for the editor to start at. */
  top: RefObject<number | undefined>;
};
/** A buffer and what saving it needs. */
export type Kept = FileBuffer & {
  endings: LineEndings;
  /** The model's version that is on disk. */
  saved: number;
  timer?: number;
  writing?: Promise<void>;
};

/** A buffer of `file` as it is on disk; `onEdit` runs after every change of its text. */
export function bufferOf(
  monaco: Monaco,
  file: Pick<WorkspaceFile, 'text' | 'readOnly'>,
  path: string,
  onEdit: () => void,
) {
  const model = modelOf(monaco, file.text, path, file.readOnly);
  const endings = readEndings(file.text);
  const saved = model.getAlternativeVersionId();
  const buffer: Kept = {
    monaco,
    model,
    view: { current: null },
    top: { current: undefined },
    endings,
    saved,
  };
  model.onDidChangeContent(({ changes }) => {
    followEdit(buffer.endings, changes);
    onEdit();
  });
  return buffer;
}

/** The buffer takes the text on disk, its edits dropped. */
export function takeText(buffer: Kept, text: string) {
  replaceText(buffer.model, text);
  buffer.endings = readEndings(text);
  buffer.saved = buffer.model.getAlternativeVersionId();
  window.clearTimeout(buffer.timer);
}

/** The buffer's text with the line endings its file has. */
export const textOf = (buffer: Kept) => textWithEndings(buffer.model, buffer.endings);
