import { type ReactNode, use } from 'react';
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
  if (!data) return props.children;
  return (
    <FileImage
      project={data.project}
      file={{ checkout: data.checkout, path: data.path }}
      alt={props.alt}
      onOpen={() => void files.follow(target)}
    >
      {props.children}
    </FileImage>
  );
}
