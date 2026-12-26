import { type ReactNode, use, useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { FileImage } from '@/features/files/viewer/FileImage';
import { useOptional } from '@/lib/calls/useCommand';
import { type SessionFiles, SessionFilesContext } from '../../pane/files/sessionFiles';

/** An image a chat names by its path, read from its session's folder; `children` when there is none. */
export function ChatImage(props: { target: string; alt: string; children: ReactNode }) {
  const files = use(SessionFilesContext);
  if (!files?.session) return props.children;
  return <Found {...props} files={files} session={files.session} />;
}

function Found(props: {
  target: string;
  alt: string;
  children: ReactNode;
  files: SessionFiles;
  session: string;
}) {
  const { session, target, files } = props;
  const { data } = useOptional('files.link', { session, target });
  const [open, setOpen] = useState(false);
  if (!data) return props.children;
  return (
    <>
      <FileImage
        project={data.project}
        file={{ checkout: data.checkout, path: data.path }}
        alt={props.alt}
        onOpen={() => setOpen(true)}
      >
        {props.children}
      </FileImage>
      {open && (
        <ActionDialog
          testId="chat-image"
          title={props.alt || 'Image'}
          description={target}
          size="large"
          finished
          submit={{ label: 'Close', testId: 'close-image', disabled: false }}
          onSubmit={() => setOpen(false)}
          onCancel={() => setOpen(false)}
          aside={
            <Button
              type="button"
              variant="outline"
              onClick={() => {
                setOpen(false);
                void files.follow(target);
              }}
            >
              Open in Files
            </Button>
          }
        >
          <FileImage
            project={data.project}
            file={{ checkout: data.checkout, path: data.path }}
            alt={props.alt}
            onOpen={() => setOpen(false)}
          >
            {props.children}
          </FileImage>
        </ActionDialog>
      )}
    </>
  );
}
