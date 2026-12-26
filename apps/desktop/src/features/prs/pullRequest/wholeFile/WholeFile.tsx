import type { PrDetail } from '@mesa/core';
import { MessageSquarePlus, X } from 'lucide-react';
import { Children, type ReactNode, useRef, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { Button } from '@/components/ui/button';
import { CodeEditor } from '@/features/files/editor/CodeEditor';
import type { ViewState } from '@/features/files/editor/monaco/loadMonaco';
import { useEditorSettings } from '@/features/files/editor/useEditorSettings';
import { useTextBuffer } from '@/features/files/editor/useTextBuffer';
import type { DiffFile } from '@/features/git/diff/diffFiles';
import { nameOf } from '@/lib/text/path';
import { usePrFile } from './usePrFile';

/** One file whole in the editor, read only, as it is at the pull request's head; over the diff. */
export function WholeFile(props: {
  pr: PrDetail;
  file: DiffFile;
  /** Writes a comment on one of its lines. */
  onComment: (line: number) => void;
  onClose: () => void;
  /** The comments being written on it. */
  children?: ReactNode;
}) {
  const { file, onClose } = props;
  const { read, retry } = usePrFile(props.pr, file.path);
  const [line, setLine] = useState(file.firstLine ?? 1);
  return (
    <section
      aria-label={`${file.path}, whole`}
      data-testid="whole-file"
      className="absolute inset-0 z-20 flex min-w-0 flex-col bg-background"
    >
      <div className="flex h-10 shrink-0 items-center gap-1 border-b bg-card px-1.5">
        <TabLine
          label="Changes or the file"
          look="pill"
          tabs={[
            ['changes', 'Changes'],
            ['file', nameOf(file.path)],
          ]}
          value="file"
          onChange={(tab) => tab === 'changes' && onClose()}
        />
        <IconButton label="Close file" icon={X} size="icon-xs" onClick={onClose} />
      </div>
      <div className="flex min-h-10 shrink-0 items-center gap-3 border-b py-1 pr-1.5 pl-3">
        <p className="min-w-0 flex-1 truncate text-muted-foreground text-xs">
          <span className="font-mono">{file.path}</span> as in this pull request, read only
        </p>
        {read?.ok && (
          <Button size="xs" variant="outline" onClick={() => props.onComment(line)}>
            <MessageSquarePlus aria-hidden />
            Comment on line {line}
          </Button>
        )}
      </div>
      {Children.count(props.children) > 0 && (
        <div className="max-h-1/2 shrink-0 overflow-y-auto border-b px-3">{props.children}</div>
      )}
      {!read ? (
        <CenteredState message="Reading the file..." />
      ) : read.ok ? (
        <ReadOnlyText
          path={file.path}
          text={read.data.text}
          line={file.firstLine}
          onLine={setLine}
        />
      ) : read.error.code === 'usage' ? (
        <CenteredState message={read.error.message} />
      ) : (
        <RetryState message={read.error.message} onRetry={retry} />
      )}
    </section>
  );
}

/** `text` in the editor, at its first changed `line`. */
function ReadOnlyText(props: {
  path: string;
  text: string;
  line?: number;
  onLine: (line: number) => void;
}) {
  const { settings } = useEditorSettings();
  const buffer = useTextBuffer({ path: props.path, value: props.text, onChange: () => {} });
  // Once: the editor made again when the screen is shown again starts where it was left.
  const [jump, setJump] = useState<{ line?: number } | undefined>({ line: props.line });
  const view = useRef<ViewState>(null);
  if (!buffer) return <CenteredState message="Opening the editor..." />;
  return (
    <CodeEditor
      monaco={buffer.monaco}
      model={buffer.model}
      label={`${props.path}, read only`}
      settings={settings}
      view={view}
      jump={jump}
      onJumped={() => setJump(undefined)}
      onLine={props.onLine}
      readOnly
    />
  );
}
