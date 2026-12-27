import type { CallResult } from '@mesa/core/phone';
import Pencil from 'lucide-react-native/icons/pencil';
import { use, useState } from 'react';
import { Screen } from '@/components/Screen';
import { Text } from '@/components/ui/text';
import type { MacRead } from '../mac/tryCall';
import { BarButton } from './BarButton';
import { FileBody } from './FileBody';
import { FileEditor } from './FileEditor';
import { FileTitle } from './FileTitle';
import type { TextFile } from './useFileEdit';

/** A file once read: shown, with Edit for a text the Mac can save, or open in its editor. */
export function FileView({
  id,
  path,
  file,
  onReload,
}: {
  id: string;
  path: string;
  file: Promise<MacRead<CallResult<'file'>>>;
  onReload: () => void;
}) {
  const read = use(file);
  // What this screen saved, which is newer than what it read.
  const [saved, setSaved] = useState<TextFile & { over: typeof file }>();
  const [editing, setEditing] = useState<TextFile>();
  const own = saved?.over === file ? saved : undefined;
  const result = own ? { kind: 'text' as const, ...own } : read.result;
  // An older Mac names no revision, and saves nothing.
  const editable =
    result?.kind === 'text' && result.revision !== undefined
      ? { text: result.text, revision: result.revision }
      : undefined;
  if (editing)
    return (
      <FileEditor
        id={id}
        path={path}
        file={editing}
        onClose={() => setEditing(undefined)}
        onSaved={(now) => {
          setSaved({ ...now, over: file });
          setEditing(undefined);
        }}
        onReload={() => {
          setEditing(undefined);
          onReload();
        }}
      />
    );
  return (
    <Screen>
      <FileTitle
        path={path}
        right={
          editable
            ? () => <BarButton icon={Pencil} label="Edit" onPress={() => setEditing(editable)} />
            : undefined
        }
      />
      <Text selectable className="font-mono text-muted-foreground text-sm">
        {path}
      </Text>
      {own ? (
        <Text accessibilityLiveRegion="polite" variant="muted">
          Saved. It shows in this session's Changes.
        </Text>
      ) : null}
      <FileBody path={path} result={result} error={read.error} />
    </Screen>
  );
}
