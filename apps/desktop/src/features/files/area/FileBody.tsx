import { useCallback, useSyncExternalStore } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Button } from '@/components/ui/button';
import { useCommand, useLook } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';
import { CodeEditor } from '../editor/CodeEditor';
import { CompareEditor } from '../editor/CompareEditor';
import type { TextModel } from '../editor/monaco/loadMonaco';
import type { EditorSettings } from '../editor/useEditorSettings';
import type { FileBuffer } from '../tabs/buffer';
import type { FileTabs } from '../tabs/fileTabs';
import type { FileTab } from '../tabs/tab';
import { useFileBuffer } from '../tabs/useFileTabs';
import { FileViewer } from '../viewer/FileViewer';

/** How often the file shown is checked against the disk, where the agent works too. */
const CHECK_MS = 2000;

/** The file of the tab shown: its editor, it rendered or drawn, or what changed in it. */
export function FileBody(props: {
  tabs: FileTabs;
  tab: FileTab;
  project: string;
  settings: EditorSettings;
}) {
  const { tabs, tab, settings } = props;
  const look = useLook();
  const { id } = tab;
  useEvery(
    useCallback(() => tabs.check(id, look), [tabs, id, look]),
    CHECK_MS,
  );
  const buffer = useFileBuffer(tabs, id);
  if (tab.error)
    return (
      <CenteredState
        alert
        message={tab.error}
        action={
          <Button size="sm" variant="outline" onClick={() => void tabs.reload(id)}>
            Try again
          </Button>
        }
      />
    );
  if (tab.viewed)
    return (
      <FileViewer
        key={id}
        file={tab.viewed}
        onLoadAnyway={() => void tabs.showLarge(id)}
        onSource={() => void tabs.showSource(id, true)}
      />
    );
  if (!tab.ready || !buffer) return <CenteredState message="Opening the file..." />;
  const editor = {
    monaco: buffer.monaco,
    model: buffer.model,
    view: buffer.view,
    label: tab.path,
    settings,
    readOnly: tab.readOnly,
    onBlur: () => tabs.left(id),
  };
  return (
    <>
      {tab.readOnly && (
        <p role="status" className="shrink-0 border-b px-3 py-1.5 text-muted-foreground text-xs">
          Over 2 MB: this file opens to read only, without colours.
        </p>
      )}
      {tab.view === 'preview' ? (
        <div
          data-testid="markdown-preview"
          className="prose prose-sm min-h-0 max-w-none flex-1 overflow-auto p-4 text-sm"
        >
          <Preview model={buffer.model} />
        </div>
      ) : tab.view === 'changes' ? (
        <Changes {...props} editor={editor} />
      ) : tab.view === 'compare' && tab.conflict?.disk ? (
        <CompareEditor key={id} {...editor} original={tab.conflict.disk.text} />
      ) : (
        <CodeEditor key={id} {...editor} jump={tab.jump} onJumped={() => tabs.jumped(id)} />
      )}
    </>
  );
}

/** The Markdown as it is typed now. */
function Preview({ model }: { model: TextModel }) {
  const changed = (tell: () => void) => {
    const listening = model.onDidChangeContent(tell);
    return () => listening.dispose();
  };
  return <MarkdownView text={useSyncExternalStore(changed, () => model.getValue())} />;
}

/** The file against its text in the last commit. */
function Changes(props: {
  tab: FileTab;
  project: string;
  editor: FileBuffer & { label: string; settings: EditorSettings; readOnly?: boolean };
}) {
  const { tab, project, editor } = props;
  const head = useCommand('files.head', { project, checkout: tab.checkout, path: tab.path });
  if (head.error)
    return (
      <CenteredState
        alert
        message={`The last commit's text could not be read: ${head.error.message}`}
      />
    );
  if (!head.data) return <CenteredState message="Reading the last commit..." />;
  return <CompareEditor key={tab.id} {...editor} original={head.data.text} />;
}
