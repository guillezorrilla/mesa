import { ClipboardCopy, ExternalLink, FolderSearch } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { type FileThere, useViewerActions } from './useViewerActions';

/** What the Mac does with a file that is drawn, beside its viewer's own controls. */
export function ViewerActions(props: { file: FileThere; copies?: boolean; launches?: boolean }) {
  const { away, copyImage, reveal, launch } = useViewerActions(props.file);
  return (
    <>
      {props.copies && (
        <IconButton
          label="Copy image"
          icon={ClipboardCopy}
          disabled={away}
          onClick={() => void copyImage()}
        />
      )}
      {props.launches && (
        <IconButton
          label="Open in default app"
          icon={ExternalLink}
          disabled={away}
          onClick={() => void launch()}
        />
      )}
      <IconButton
        label="Reveal in Finder"
        icon={FolderSearch}
        disabled={away}
        onClick={() => void reveal()}
      />
    </>
  );
}
