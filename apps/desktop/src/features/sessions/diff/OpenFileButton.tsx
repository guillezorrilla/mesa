import { FileInput } from 'lucide-react';
import { use } from 'react';
import { Button } from '@/components/ui/button';
import { wayOf } from '@/features/files/useOpenFile';
import { SessionFilesContext } from '../pane/files/sessionFiles';

/** Opens the diff's file itself, at its first changed line. */
export function OpenFileButton(props: { session: string; path: string; line?: number }) {
  const files = use(SessionFilesContext);
  if (!files) return null;
  const { session, path, line } = props;
  return (
    <Button
      variant="ghost"
      size="xs"
      onClick={(event) => files.open(session, { path, line }, wayOf(event))}
    >
      <FileInput aria-hidden /> Open file
    </Button>
  );
}
