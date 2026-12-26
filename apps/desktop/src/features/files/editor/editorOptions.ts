import type { editor } from 'monaco-editor/editor';
import type { EditorSettings } from './useEditorSettings';

/** What the editor and its diff share: the person's settings and Mesa's fixed choices. */
export const editorOptions = (settings: EditorSettings) =>
  ({
    fontFamily: settings.fontFamily,
    fontSize: settings.fontSize,
    lineHeight: 1.6,
    wordWrap: settings.wordWrap ? 'on' : 'off',
    automaticLayout: true,
    minimap: { enabled: false },
    // Nothing of Mesa's is drawn there, so it would be an empty strip.
    glyphMargin: false,
    lineNumbersMinChars: 3,
    scrollBeyondLastLine: false,
    renderLineHighlight: 'all',
    overviewRulerLanes: 0,
    // Drawn over the edges of a narrow pane otherwise.
    fixedOverflowWidgets: true,
    // A file's own separators are its text: never a question, never changed.
    unusualLineTerminators: 'off',
    padding: { top: 8, bottom: 8 },
  }) satisfies editor.IEditorOptions;
