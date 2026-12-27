import { use } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Switch } from '@/components/ui/switch';
import { SettingRow } from '@/features/settings/SettingRow';
import { SettingSection } from '@/features/settings/SettingSection';
import { ChatReading } from './reading';

export function ReadingDialog({ close }: { close: () => void }) {
  const { settings, save } = use(ChatReading);
  const toggle = (
    key:
      | 'smooth'
      | 'timestamps'
      | 'stats'
      | 'steps'
      | 'thinking'
      | 'sticky'
      | 'minimap'
      | 'divider'
      | 'spellcheck',
    title: string,
  ) => (
    <SettingRow
      title={title}
      htmlFor={key}
      control={
        <Switch
          id={key}
          aria-label={title}
          checked={settings[key]}
          onCheckedChange={(value) => save({ [key]: value })}
        />
      }
    />
  );
  return (
    <ActionDialog
      testId="chat-settings"
      title="Chat settings"
      description="Changes apply to chats in this profile on this device."
      size="medium"
      finished
      kept
      submit={{ label: 'Done', testId: 'chat-settings-done', disabled: false }}
      onSubmit={close}
      onCancel={close}
    >
      <SettingSection
        id="chat-reading"
        title="Reading"
        description="Choose how messages and new steps appear."
      >
        <SettingRow
          title="Reading width"
          control={
            <SegmentedControl
              label="Reading width"
              options={[
                ['compact', 'Compact'],
                ['comfortable', 'Comfortable'],
                ['full', 'Full'],
              ]}
              value={settings.width}
              onChange={(width) => save({ width })}
            />
          }
        />
        <SettingRow
          title="Text size"
          control={
            <SegmentedControl
              label="Text size"
              options={[
                [13, 'Small'],
                [15, 'Medium'],
                [17, 'Large'],
                [19, 'Larger'],
              ]}
              value={settings.size}
              onChange={(size) => save({ size })}
            />
          }
        />
        {toggle('smooth', 'Smooth streaming text')}
        {toggle('timestamps', 'Show timestamps')}
        {toggle('stats', 'Show turn stats')}
        {toggle('steps', 'Start steps expanded')}
        {toggle('thinking', 'Start thinking expanded')}
      </SettingSection>
      <SettingSection
        id="chat-navigation"
        title="Navigation"
        description="Keep your place in long conversations."
      >
        {toggle('sticky', 'Sticky prompt')}
        {toggle('minimap', 'Turn minimap')}
        {toggle('divider', 'Where you left off')}
      </SettingSection>
      <SettingSection
        id="chat-writing"
        title="Writing"
        description="Shift+Enter always starts a new line."
      >
        <SettingRow
          title="Send with"
          control={
            <SegmentedControl
              label="Send with"
              options={[
                ['enter', 'Enter'],
                ['command', 'Cmd+Enter'],
              ]}
              value={settings.shortcut}
              onChange={(shortcut) => save({ shortcut })}
            />
          }
        />
        {toggle('spellcheck', 'Spellcheck')}
      </SettingSection>
    </ActionDialog>
  );
}
