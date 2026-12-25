import { type RefObject, Suspense } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { useCommand, useLook } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';
import { CodeEditor } from '../editor/CodeEditor';
import { CompareEditor } from '../editor/CompareEditor';
import type { EditorSettings } from '../editor/useEditorSettings';
import { isMarkdown } from '../isMarkdown';
import { type Rendered, RenderedFile } from '../rendered/RenderedFile';
import type { FileBuffer } from '../tabs/buffer';
import type { FileTabs } from '../tabs/fileTabs';
import { isLarge } from '../tabs/firstView';
import type { FileTab } from '../tabs/tab';
import { useFileBuffer } from '../tabs/useFileTabs';
import { DrawnFile, FileViewer } from '../viewer/lazyViewers';

/** How often the file shown is checked against the disk, where the agent works too. */
const CHECK_MS = 2000;
const OPENING = <CenteredState message="Opening the file..." />;

/** The file of the tab shown: its editor, it rendered or drawn, or what changed in it. */
export function FileBody(props: {
  tabs: FileTabs;
  tab: FileTab;
  project: string;
  settings: EditorSettings;
  /** The rendered text, while it is what shows. */
  text: RefObject<Rendered | null>;
  outline: boolean;
  onCopy: (text: string, what: string) => void;
  onWebLink?: (url: string) => void;
  /** The line the source's cursor is on. */
  onLine: (line: number) => void;
}) {
  const { tabs, tab, settings } = props;
  const look = useLook();
  const { id } = tab;
  useEvery(() => tabs.check(id, look), CHECK_MS);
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
      <Suspense fallback={OPENING}>
        <FileViewer
          key={id}
          file={tab.viewed}
          onLoadAnyway={() => void tabs.showLarge(id)}
          place={tabs.place(id)}
        />
      </Suspense>
    );
  if (!tab.ready || !buffer) return OPENING;
  /** Drawn by a viewer: Markdown is a text to read. */
  const viewer = tab.view === 'rendered' && !isMarkdown(tab.path);
  const editor = {
    monaco: buffer.monaco,
    model: buffer.model,
    view: buffer.view,
    top: buffer.top,
    label: tab.path,
    settings,
    readOnly: tab.readOnly,
    onBlur: () => tabs.left(id),
  };
  return (
    <>
      {tab.readOnly && !viewer && (
        <p role="status" className="shrink-0 border-b px-3 py-1.5 text-muted-foreground text-xs">
          Over 2 MB: this file opens to read only, without colours.
        </p>
      )}
      {tab.view === 'edit' && isMarkdown(tab.path) && isLarge(buffer.model.getValueLength()) && (
        <p
          role="status"
          className="flex shrink-0 items-center gap-3 border-b px-3 py-1.5 text-muted-foreground text-xs"
        >
          Over 1 MB: this file opens as its source.
          <Button size="xs" variant="outline" onClick={() => tabs.setView(id, 'rendered')}>
            Open rendered
          </Button>
        </p>
      )}
      {viewer ? (
        <Suspense fallback={OPENING}>
          <DrawnFile
            key={id}
            tabs={tabs}
            tab={tab}
            project={props.project}
            buffer={buffer}
            onWebLink={props.onWebLink}
          />
        </Suspense>
      ) : tab.view === 'rendered' ? (
        <RenderedFile
          key={id}
          ref={props.text}
          tabs={tabs}
          tab={tab}
          project={props.project}
          buffer={buffer}
          outline={props.outline}
          onCopy={props.onCopy}
          onWebLink={props.onWebLink}
        />
      ) : tab.view === 'changes' ? (
        // Read again after a commit, which leaves nothing changed.
        <Changes key={tab.head} {...props} editor={editor} />
      ) : tab.view === 'compare' && tab.conflict?.disk ? (
        <CompareEditor key={id} {...editor} original={tab.conflict.disk.text} />
      ) : (
        <CodeEditor
          key={id}
          {...editor}
          jump={tab.jump}
          onJumped={() => tabs.jumped(id)}
          onLine={props.onLine}
        />
      )}
    </>
  );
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
