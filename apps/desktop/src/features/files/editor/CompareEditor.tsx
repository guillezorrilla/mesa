import { type RefObject, useEffect, useEffectEvent, useRef } from 'react';
import { cn } from '@/lib/utils';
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
  // Git gives no text for a file that is new, which the editor takes for one empty line removed.
  const isNew = original === '';
  const options = {
    ...editorOptions(settings),
    // Room for a line's sign between its number and its text.
    lineDecorationsWidth: 24,
    // A new file has only the numbers it has now. Monaco reads this and leaves it out of its types.
    hideOriginalLineNumbers: isNew,
    readOnly: props.readOnly ?? false,
    modifiedAriaLabel: props.label,
    originalAriaLabel: `${props.label}, before`,
  };
  const create = useEffectEvent((parent: HTMLElement) =>
    monaco.editor.createDiffEditor(parent, {
      ...options,
      renderOverviewRuler: false,
      // An empty strip beside the numbers but for one icon while the pointer is on a change.
      renderGutterMenu: false,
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
  return (
    <div
      ref={host}
      data-testid="compare-editor"
      className={cn(
        'min-h-0 min-w-0 flex-1 [&_.delete-sign]:text-state-failed! [&_.insert-sign]:text-state-idle!',
        // Beside an added line, where the file before had none, there is nothing removed to tint.
        '[&_.margin-view-zones>.gutter-delete]:bg-transparent!',
        isNew && '[&_.inline-deleted-margin-view-zone]:hidden! [&_.line-delete]:hidden!',
      )}
    />
  );
}
