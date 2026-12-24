import { type RefObject, useEffect, useEffectEvent, useRef } from 'react';
import { useInterfaceDark } from '@/lib/window/useInterfaceDark';
import type { Jump } from '../tabs/tab';
import { editorOptions } from './editorOptions';
import type { Monaco, TextModel, ViewState } from './monaco/loadMonaco';
import { applyTheme } from './monaco/theme';
import type { EditorSettings } from './useEditorSettings';

/** Keeps every editor in the interface's colours, light or dark. */
export function useEditorTheme(monaco: Monaco) {
  const dark = useInterfaceDark();
  useEffect(() => applyTheme(monaco, dark), [monaco, dark]);
}

/**
 * Monaco on `model`, filling its parent. The model and `view` (the cursor, the scroll, the folds)
 * are the caller's, so the editor comes back as it was after it was hidden or another file shown.
 */
export function CodeEditor(props: {
  monaco: Monaco;
  model: TextModel;
  view?: RefObject<ViewState | null>;
  label: string;
  settings: EditorSettings;
  readOnly?: boolean;
  /** Where to put the cursor, and what to select there, once for each new object. */
  jump?: Jump;
  onJumped?: () => void;
  onBlur?: () => void;
}) {
  const { monaco, model, settings, readOnly = false, jump } = props;
  const host = useRef<HTMLDivElement>(null);
  const status = useRef<HTMLDivElement>(null);
  const editor = useRef<ReturnType<Monaco['editor']['create']>>(null);
  useEditorTheme(monaco);
  const options = { ...editorOptions(settings), readOnly, ariaLabel: props.label };
  const create = useEffectEvent((parent: HTMLElement) =>
    monaco.editor.create(parent, { ...options, model }),
  );
  const { view } = props;
  const blurred = useEffectEvent(() => props.onBlur?.());
  // biome-ignore lint/correctness/useExhaustiveDependencies: each file makes a new editor.
  useEffect(() => {
    if (!host.current) return;
    const created = create(host.current);
    editor.current = created;
    if (view?.current) created.restoreViewState(view.current);
    const blur = created.onDidBlurEditorWidget(blurred);
    return () => {
      if (view) view.current = created.saveViewState();
      editor.current = null;
      blur.dispose();
      created.dispose();
    };
  }, [monaco, model, view]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the options are what these make.
  useEffect(() => {
    editor.current?.updateOptions(options);
    model.updateOptions({ tabSize: settings.tabSize, indentSize: settings.tabSize });
  }, [settings, readOnly, props.label, model]);
  const vim = settings.vim && !readOnly;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new editor (its model) starts anew.
  useEffect(() => {
    if (!vim) return;
    let mode: { dispose: () => void } | undefined;
    let shown = true;
    void import('monaco-vim').then(({ initVimMode }) => {
      if (shown && editor.current) mode = initVimMode(editor.current, status.current);
    });
    return () => {
      shown = false;
      mode?.dispose();
    };
  }, [vim, monaco, model]);
  const jumped = useEffectEvent(() => props.onJumped?.());
  useEffect(() => {
    const shown = editor.current;
    if (!jump || !shown) return;
    if (jump.line) {
      const line = Math.min(jump.line, model.getLineCount());
      const { column = 1, length = 0 } = jump;
      const range = {
        startLineNumber: line,
        startColumn: column,
        endLineNumber: line,
        endColumn: column + length,
      };
      shown.setSelection(range);
      shown.revealRangeInCenter(range);
    }
    shown.focus();
    jumped();
  }, [jump, model]);
  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col">
      <div ref={host} data-testid="code-editor" className="min-h-0 min-w-0 flex-1" />
      {vim && (
        <div
          ref={status}
          data-testid="vim-status"
          className="shrink-0 border-t px-3 py-1 font-mono text-xs text-muted-foreground"
        />
      )}
    </div>
  );
}
