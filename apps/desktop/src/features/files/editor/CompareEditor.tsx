import { type RefObject, useEffect, useEffectEvent, useRef } from 'react';
import { editorOptions } from './editorOptions';
import type { Monaco, TextModel, ViewState } from './monaco/loadMonaco';
import type { EditorSettings } from './useEditorSettings';
import { useEditorTheme } from './useEditorTheme';

/**
 * `model` against `original`, line by line, in the editor's place: still edited there, and with the
 * same cursor and scroll (`view`). Side by side where there is room for two.
 */
export function CompareEditor(props: {
  monaco: Monaco;
  original: string;
  model: TextModel;
  view: RefObject<ViewState | null>;
  label: string;
  settings: EditorSettings;
  readOnly?: boolean;
  onBlur?: () => void;
}) {
  const { monaco, original, model, view, settings } = props;
  const host = useRef<HTMLDivElement>(null);
  useEditorTheme(monaco);
  const options = {
    ...editorOptions(settings),
    readOnly: props.readOnly ?? false,
    modifiedAriaLabel: props.label,
    originalAriaLabel: `${props.label}, before`,
  };
  const create = useEffectEvent((parent: HTMLElement) =>
    monaco.editor.createDiffEditor(parent, {
      ...options,
      renderOverviewRuler: false,
      hideUnchangedRegions: { enabled: true },
    }),
  );
  const blurred = useEffectEvent(() => props.onBlur?.());
  const shown = useRef<ReturnType<Monaco['editor']['createDiffEditor']>>(null);
  useEffect(() => {
    if (!host.current) return;
    const before = monaco.editor.createModel(original, model.getLanguageId());
    const diff = create(host.current);
    shown.current = diff;
    const comparison = diff.createViewModel({ original: before, modified: model });
    diff.setModel(comparison);
    const editor = diff.getModifiedEditor();
    if (view.current) editor.restoreViewState(view.current);
    const blur = editor.onDidBlurEditorWidget(blurred);
    return () => {
      view.current = editor.saveViewState();
      shown.current = null;
      blur.dispose();
      diff.dispose();
      // Cancels one still running, which would fail on the model disposed under it.
      comparison.dispose();
      before.dispose();
    };
  }, [monaco, model, original, view]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the options are what these make.
  useEffect(() => {
    shown.current?.updateOptions(options);
  }, [settings, props.readOnly, props.label]);
  return <div ref={host} data-testid="compare-editor" className="min-h-0 min-w-0 flex-1" />;
}
