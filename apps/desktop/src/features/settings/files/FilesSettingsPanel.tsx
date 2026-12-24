import { BookOpenText, FolderOpen, Keyboard, Save, SpellCheck, Type, WrapText } from 'lucide-react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ChoiceField } from '../controls/ChoiceField';
import { RangeField } from '../controls/RangeField';
import { TextField } from '../controls/TextField';
import { ToggleField } from '../controls/ToggleField';
import { Held } from '../Held';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import { useSettings } from '../useSettings';
import { EditorPicker } from './EditorPicker';

const MARKDOWN = [
  ['rendered', 'Rendered'],
  ['source', 'Source'],
] as const;
const OPEN_IN = [
  ['mesa', 'Mesa'],
  ['external', 'My editor'],
] as const;

/** Where a file opens, which editor is the person's own, and how Mesa's behaves. */
export function FilesSettingsPanel() {
  const { config, acting, save } = useSettings();
  const { editor } = config;
  const chosen = editor.external.length > 0;
  return (
    <>
      <SettingSection
        id="files-open"
        title="Opening files"
        description="Where a file opens when you click it"
      >
        <SettingRow
          icon={FolderOpen}
          title="Open files in"
          description={
            chosen
              ? 'A click on a path in chat, the terminal, search or a diff. Shift Cmd click does the other one, once.'
              : 'A click on a path in chat, the terminal, search or a diff. Choose your editor below to open them there.'
          }
          keywords="external editor vscode cursor zed click path"
          control={
            <Held path="editor.openIn" value={editor.openIn === 'mesa' ? 'Mesa' : 'My editor'}>
              <SegmentedControl
                label="Open files in"
                options={OPEN_IN}
                value={editor.openIn}
                disabled={acting || !chosen}
                onChange={(place) => save('editor.openIn', place)}
              />
            </Held>
          }
        />
        <EditorPicker />
      </SettingSection>
      <SettingSection
        id="files-editor"
        title="Mesa's editor"
        description="How a file reads and saves"
      >
        <SettingRow
          icon={Save}
          title="Save by itself"
          description="When you leave the file and after a short pause. It stops and asks if the agent changed the file first."
          keywords="autosave auto save"
          htmlFor="editor-autosave"
          control={
            <ToggleField id="editor-autosave" path="editor.autosave" checked={editor.autosave} />
          }
        />
        <SettingRow
          icon={WrapText}
          title="Wrap long lines"
          description="Option Z turns it on and off in a file."
          htmlFor="editor-word-wrap"
          control={
            <ToggleField id="editor-word-wrap" path="editor.wordWrap" checked={editor.wordWrap} />
          }
        />
        <SettingRow
          icon={BookOpenText}
          title="Open Markdown as"
          description="Rendered to read it, or its source to edit it. The file's header switches between them."
          keywords="markdown md preview rendered source"
          control={
            <Held
              path="editor.markdown"
              value={editor.markdown === 'rendered' ? 'Rendered' : 'Source'}
            >
              <SegmentedControl
                label="Open Markdown as"
                options={MARKDOWN}
                value={editor.markdown}
                disabled={acting}
                onChange={(view) => save('editor.markdown', view)}
              />
            </Held>
          }
        />
        <SettingRow
          icon={Keyboard}
          title="Vim keys"
          description="Also in the menu of each file."
          keywords="vim mode"
          htmlFor="editor-vim"
          control={<ToggleField id="editor-vim" path="editor.vim" checked={editor.vim} />}
        />
        <SettingRow
          icon={Type}
          title="Text size"
          description={`In pixels (${editor.fontSize})`}
          keywords="font size"
          htmlFor="editor-font-size"
          control={
            <RangeField
              id="editor-font-size"
              path="editor.fontSize"
              value={editor.fontSize}
              min={10}
              max={24}
            />
          }
        />
        <SettingRow
          icon={SpellCheck}
          title="Font"
          description="Empty, it is the terminal's."
          htmlFor="editor-font"
          control={
            <TextField
              id="editor-font"
              path="editor.fontFamily"
              value={editor.fontFamily ?? ''}
              placeholder={config.terminal.fontFamily}
              // Saved whole, so an empty field takes the font out.
              onSave={(font) =>
                save('editor', { ...editor, fontFamily: String(font).trim() || undefined })
              }
            />
          }
        />
        <SettingRow
          title="Tab size"
          description="Spaces a Tab stands for"
          htmlFor="editor-tab-size"
          control={
            <ChoiceField
              id="editor-tab-size"
              path="editor.tabSize"
              value={String(editor.tabSize)}
              toValue={Number}
              // The schema's whole range, 2 to 8.
              options={['2', '3', '4', '5', '6', '7', '8'].map((size) => [size, size] as const)}
            />
          }
        />
      </SettingSection>
    </>
  );
}
