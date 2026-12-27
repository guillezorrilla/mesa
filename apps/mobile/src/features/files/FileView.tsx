import Pencil from 'lucide-react-native/icons/pencil';
import { use, useState } from 'react';
import { Screen } from '@/components/Screen';
import { Text } from '@/components/ui/text';
import { BarButton } from './BarButton';
import { FileBody } from './FileBody';
import { FileEditor } from './FileEditor';
import { FileTitle } from './FileTitle';
import { afterReload, type Editing, type FileRead } from './fileReload';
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
  file: Promise<FileRead>;
  onReload: () => void;
}) {
  const read = use(file);
  // What this screen saved, which is newer than what it read.
  const [saved, setSaved] = useState<TextFile & { over: typeof read.result }>();
  const [editing, setEditing] = useState<Editing>();
  if (editing) {
    const next = afterReload(editing, file, read);
    if (next !== editing) setEditing(next);
  }
  const own = saved?.over === read.result ? saved : undefined;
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
        file={editing.file}
        reloading={editing.reloadFrom !== undefined}
        reloadError={editing.error}
        onClose={() => setEditing(undefined)}
        onSaved={(now) => {
          setSaved({ ...now, over: read.result });
          setEditing(undefined);
        }}
        onReload={() => {
          setEditing({ file: editing.file, reloadFrom: file });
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
            ? () => (
                <BarButton
                  icon={Pencil}
                  label="Edit"
                  onPress={() => setEditing({ file: editable })}
                />
              )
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
