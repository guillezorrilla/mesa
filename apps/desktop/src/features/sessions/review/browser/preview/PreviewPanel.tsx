import { ArrowLeft, Code, Copy, RotateCw, X } from 'lucide-react';
import { use } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { useToast } from '@/components/status/Toast';
import { CutStartText } from '@/components/text/CutStartText';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { PreviewPage } from '@/lib/bridge/platform';
import { SessionFilesContext } from '../../../pane/files/sessionFiles';
import { PanelBody } from '../../../pane/PanelBody';
import { PreviewWant } from './PreviewWant';
import { usePreview } from './usePreview';

/** An HTML file of the session's folder as its page, sandboxed (CONTEXT.md, HTML preview). */
export function PreviewPanel(props: {
  sessionId: string;
  page: PreviewPage;
  covered?: boolean;
  /** Back to the browser. */
  onClose: () => void;
}) {
  const { sessionId } = props;
  const files = use(SessionFilesContext);
  const { clipboard } = usePlatform();
  const toast = useToast();
  const preview = usePreview(props);
  const { wants, back } = preview;
  const copyPath = async () => {
    try {
      await clipboard.write(preview.path);
      toast('Copied the path', 'confirmation');
    } catch (error) {
      toast(`Could not copy the path: ${String(error)}`);
    }
  };
  return (
    <PanelBody label="HTML preview">
      <div className="flex h-10 shrink-0 items-center gap-1 border-b px-3">
        {back && <IconButton label="Back" icon={ArrowLeft} onClick={back} />}
        <CutStartText
          text={preview.path}
          testId="preview-path"
          className="min-w-0 flex-1 text-muted-foreground"
        />
        <IconButton label="Reload from disk" icon={RotateCw} onClick={preview.reload} />
        <IconButton
          label="Open source"
          icon={Code}
          onClick={() => files?.open(sessionId, { path: preview.path }, { in: 'mesa' })}
        />
        <IconButton label="Copy path" icon={Copy} onClick={() => void copyPath()} />
        <IconButton
          label="Close preview"
          icon={X}
          onClick={() => {
            preview.close();
            props.onClose();
          }}
        />
      </div>
      {preview.error && <ErrorLine className="shrink-0 border-b p-3">{preview.error}</ErrorLine>}
      {wants && (
        <PreviewWant
          wants={wants}
          onNo={preview.answered}
          onYes={() => {
            preview.answered();
            if (wants.kind === 'folder') preview.allow(wants.value);
            else files?.web(wants.value);
          }}
        />
      )}
      <section
        ref={preview.surface}
        className="min-h-0 flex-1 bg-background"
        aria-label="Preview page"
      />
    </PanelBody>
  );
}
