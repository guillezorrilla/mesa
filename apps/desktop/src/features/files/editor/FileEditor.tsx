import { useEffect, useEffectEvent, useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Button } from '@/components/ui/button';
import { isMarkdown } from '../isMarkdown';
import { CodeEditor } from './CodeEditor';
import { modelOf, type TextModel, useMonaco } from './monaco/loadMonaco';
import { useEditorSettings } from './useEditorSettings';

/**
 * One text to edit inside a page of its own (an instruction file, a skill), with a Markdown
 * preview; its `value` is the caller's. The files of a project open in the File area instead.
 */
export function FileEditor(props: {
  path: string;
  value: string;
  onChange: (text: string) => void;
  readOnly?: boolean;
  /** False when the page around the editor owns the Markdown preview. */
  previewToggle?: boolean;
}) {
  const { path, value } = props;
  const [preview, setPreview] = useState(Boolean(props.readOnly));
  const { settings } = useEditorSettings();
  const monaco = useMonaco();
  const [model, setModel] = useState<TextModel>();
  const text = useEffectEvent(() => value);
  const changed = useEffectEvent((next: string) => next !== value && props.onChange(next));
  useEffect(() => {
    if (!monaco) return;
    const made = modelOf(monaco, text(), path);
    made.onDidChangeContent(() => changed(made.getValue()));
    setModel(made);
    return () => {
      setModel(undefined);
      made.dispose();
    };
  }, [monaco, path]);
  // The page put another text there: Discard, or what it saved.
  useEffect(() => {
    if (model && !model.isDisposed() && model.getValue() !== value) model.setValue(value);
  }, [model, value]);
  const markdown = props.previewToggle !== false && isMarkdown(path);
  return (
    <div className="min-h-0 flex-1 space-y-3">
      {markdown && (
        <section className="flex gap-2" aria-label="Editor mode">
          <Button
            type="button"
            size="sm"
            variant={preview ? 'ghost' : 'secondary'}
            onClick={() => setPreview(false)}
          >
            Edit
          </Button>
          <Button
            type="button"
            size="sm"
            variant={preview ? 'secondary' : 'ghost'}
            onClick={() => setPreview(true)}
          >
            Preview
          </Button>
        </section>
      )}
      {markdown && preview ? (
        <div
          data-testid="markdown-preview"
          className="prose prose-sm max-w-none overflow-auto rounded-md border p-4 text-sm"
        >
          <MarkdownView text={value} />
        </div>
      ) : (
        <div className="flex h-[60vh] min-h-96 overflow-hidden rounded-md border">
          {monaco && model ? (
            <CodeEditor
              monaco={monaco}
              model={model}
              label={`Edit ${path}`}
              settings={settings}
              readOnly={props.readOnly}
            />
          ) : (
            <CenteredState message="Opening the editor..." />
          )}
        </div>
      )}
    </div>
  );
}
