import { Alert, TextInput, View } from 'react-native';
import { ErrorNote } from '@/components/ErrorNote';
import { KeyboardScreen } from '@/components/KeyboardScreen';
import { KeyCap } from '../terminal/KeyCap';
import { BarButton } from './BarButton';
import { FileTitle } from './FileTitle';
import { StaleFileDialog } from './StaleFileDialog';
import { type TextFile, useFileEdit } from './useFileEdit';

/** The keys an iPhone keyboard hides that notes and code need. */
const KEYS = ['Tab', '#', '-', '*', '`', '[', ']', '(', ')', '/'];

/**
 * A plain editor over a text file, in the code font: Cancel and Save in the bar, a row of keys
 * over the keyboard. Nothing typed is lost when the save is refused.
 */
export function FileEditor({
  id,
  path,
  file,
  onClose,
  onSaved,
  onReload,
}: {
  id: string;
  path: string;
  file: TextFile;
  onClose: () => void;
  onSaved: (file: TextFile) => void;
  onReload: () => void;
}) {
  const edit = useFileEdit({ id, path, file }, onSaved);
  const cancel = () => {
    if (!edit.dirty) return onClose();
    Alert.alert('Discard your changes?', 'The file on your Mac stays as it was.', [
      { text: 'Keep editing', style: 'cancel' },
      { text: 'Discard', style: 'destructive', onPress: onClose },
    ]);
  };
  return (
    <KeyboardScreen
      bar={
        <View className="gap-2 border-border border-t bg-background p-2">
          {edit.error ? <ErrorNote text={edit.error} /> : null}
          <View className="flex-row gap-1">
            {KEYS.map((key) => (
              <KeyCap key={key} label={key} name={key} onPress={() => edit.typeKey(key)} />
            ))}
          </View>
        </View>
      }
    >
      <FileTitle
        path={path}
        left={() => <BarButton label="Cancel" disabled={edit.saving} onPress={cancel} />}
        right={() => (
          <BarButton
            strong
            label={edit.saving ? 'Saving...' : 'Save'}
            disabled={!edit.dirty || edit.saving}
            onPress={edit.save}
          />
        )}
      />
      <TextInput
        multiline
        autoFocus
        value={edit.text}
        onChangeText={edit.setText}
        onSelectionChange={(event) => edit.onSelection(event.nativeEvent.selection)}
        editable={!edit.saving}
        accessibilityLabel={path}
        autoCapitalize="none"
        autoCorrect={false}
        spellCheck={false}
        smartInsertDelete={false}
        // The one keyboard on which iOS leaves quotes and dashes as they are typed.
        keyboardType="ascii-capable"
        textAlignVertical="top"
        className="flex-1 px-4 pt-3 font-mono text-foreground text-sm"
      />
      <StaleFileDialog
        open={edit.stale}
        text={edit.text}
        onReload={onReload}
        onKeep={edit.keepEditing}
      />
    </KeyboardScreen>
  );
}
