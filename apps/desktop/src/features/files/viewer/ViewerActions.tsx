import { ClipboardCopy, ExternalLink, FolderSearch } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import type { FileAt } from '@/features/git/blame/useBlame';
import { useViewerActions } from './useViewerActions';

/** What the Mac does with a file that is drawn, beside its viewer's own controls. */
export function ViewerActions(props: { file: FileAt; copies?: boolean; launches?: boolean }) {
  const { file } = props;
  const { away, copyImage, reveal, launch } = useViewerActions();
  return (
    <>
      {props.copies && (
        <IconButton
          label="Copy image"
          icon={ClipboardCopy}
          disabled={away}
          onClick={() => void copyImage(file)}
        />
      )}
      {props.launches && (
        <IconButton
          label="Open in default app"
          icon={ExternalLink}
          disabled={away}
          onClick={() => void launch(file)}
        />
      )}
      <IconButton
        label="Reveal in Finder"
        icon={FolderSearch}
        disabled={away}
        onClick={() => void reveal(file)}
      />
    </>
  );
}
