import { useEffect, useState } from 'react';
import { useToast } from '@/components/status/Toast';

export type Monaco = typeof import('monaco-editor/editor');
export type TextModel = import('monaco-editor/editor').editor.ITextModel;
export type ViewState = import('monaco-editor/editor').editor.ICodeEditorViewState;

let loading: Promise<Monaco> | undefined;
let loaded: Monaco | undefined;

/** Monaco, loaded when the first file opens and never at the app's start. */
export function loadMonaco(): Promise<Monaco> {
  loading ??= import('./setup').then(({ monaco }) => {
    loaded = monaco;
    return monaco;
  });
  // A failed load is tried again by the next file.
  loading.catch(() => {
    loading = undefined;
  });
  return loading;
}

/** What is selected in the editor that has the keyboard, when it is part of one line. */
export function selectedText() {
  const editor = loaded?.editor.getEditors().find((each) => each.hasTextFocus());
  const selection = editor?.getSelection();
  if (!selection || selection.startLineNumber !== selection.endLineNumber) return undefined;
  return editor?.getModel()?.getValueInRange(selection) || undefined;
}

/** Monaco once it is loaded. */
export function useMonaco() {
  const [monaco, setMonaco] = useState<Monaco>();
  const toast = useToast();
  useEffect(() => {
    let shown = true;
    loadMonaco().then(
      (loaded) => shown && setMonaco(loaded),
      (error) => shown && toast(`The editor did not load: ${String(error)}`),
    );
    return () => {
      shown = false;
    };
  }, [toast]);
  return monaco;
}

let models = 0;
/** A model of `text`, its language taken from `path`; `plain` leaves the colours off. */
export const modelOf = (monaco: Monaco, text: string, path: string, plain = false) =>
  monaco.editor.createModel(
    text,
    plain ? 'plaintext' : undefined,
    monaco.Uri.from({ scheme: 'mesa', authority: String(++models), path: `/${path}` }),
  );

/** The language a file at `path` is coloured as. */
export function languageOf(monaco: Monaco, path: string) {
  const probe = modelOf(monaco, '', path);
  const language = probe.getLanguageId();
  probe.dispose();
  return language;
}

/** Colours `model` as a file at `path`, which it is now. */
export const colourAs = (monaco: Monaco, model: TextModel, path: string) =>
  monaco.editor.setModelLanguage(model, languageOf(monaco, path));
