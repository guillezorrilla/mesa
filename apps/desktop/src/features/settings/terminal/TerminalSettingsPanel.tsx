import { TERMINAL_APPS } from '@mesa/core/browser';
import {
  AppWindow,
  Gauge,
  Globe,
  Keyboard,
  MessageSquareQuote,
  MousePointer2,
  PanelTop,
  SquareTerminal,
  TextCursorInput,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { ChoiceField } from '../controls/ChoiceField';
import { RangeField } from '../controls/RangeField';
import { TextField } from '../controls/TextField';
import { ToggleField } from '../controls/ToggleField';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import { useSettings } from '../useSettings';

/** The embedded terminal, prompt keys and shortcuts. */
export function TerminalSettingsPanel(props: { onShortcuts: () => void }) {
  const { config, save } = useSettings();
  const { terminal } = config;
  return (
    <>
      <SettingSection
        id="terminal"
        title="Terminal"
        description="Terminal emulator, mouse, and scrolling"
        group="Terminal"
        groupIcon={SquareTerminal}
      >
        <SettingRow
          icon={Keyboard}
          title="Option as Meta"
          description="Use the Option key as the terminal Meta modifier. Disable for keyboards that use Option for characters like @."
          htmlFor="option-as-meta"
          control={
            <ToggleField
              id="option-as-meta"
              path="terminal.optionAsMeta"
              checked={terminal.optionAsMeta}
            />
          }
        />
        <SettingRow
          icon={MousePointer2}
          title="Natural Mouse Selection"
          description="Click and drag to select text without holding Option."
          htmlFor="natural-selection"
          control={
            <ToggleField
              id="natural-selection"
              path="terminal.naturalSelection"
              checked={terminal.naturalSelection}
            />
          }
        />
        <SettingRow
          icon={MessageSquareQuote}
          title="Message Actions"
          description="Show Copy for the agent's latest reply when hovering a session terminal."
          htmlFor="message-actions"
          control={
            <ToggleField
              id="message-actions"
              path="terminal.messageActions"
              checked={terminal.messageActions}
            />
          }
        />
        <SettingRow
          icon={Globe}
          title="Open web links in"
          description="Where a link clicked in a session terminal opens: Mesa's Browser beside the session, or your default browser."
          htmlFor="web-links"
          keywords="browser url safari chrome external"
          control={
            <ChoiceField
              id="web-links"
              path="terminal.webLinks"
              value={terminal.webLinks}
              options={[
                ['mesa', "Mesa's Browser"],
                ['default', 'Default browser'],
              ]}
            />
          }
        />
        <SettingRow
          icon={Gauge}
          title="Scroll Speed"
          description={`How far the wheel scrolls: 3 follows the finger, 6 goes twice as far (${terminal.scrollSpeed})`}
          htmlFor="scroll-speed"
          control={
            <RangeField
              id="scroll-speed"
              path="terminal.scrollSpeed"
              value={terminal.scrollSpeed}
              min={1}
              max={20}
            />
          }
        />
        <SettingRow
          icon={AppWindow}
          title="Terminal Emulator"
          description='Which terminal app to use for "Open in terminal"'
          htmlFor="terminal-app"
          control={
            <ChoiceField
              id="terminal-app"
              path="terminal.app"
              value={terminal.app}
              options={TERMINAL_APPS.map((app) => [app, app] as const)}
            />
          }
        />
        <SettingRow
          icon={PanelTop}
          title="Open as New Tab"
          description="In WezTerm, open sessions as a new tab in an existing window instead of a new window"
          htmlFor="wezterm-new-tab"
          control={
            <ToggleField
              id="wezterm-new-tab"
              path="terminal.wezTermNewTab"
              checked={terminal.wezTermNewTab}
            />
          }
        />
      </SettingSection>
      <SettingSection
        id="input"
        title="Input & Shortcuts"
        description="Prompt keys and keyboard bindings"
      >
        <SettingRow
          icon={TextCursorInput}
          title="Prompt Submit"
          description="An extra key that submits a prompt in the session terminal"
          htmlFor="submit-shortcut"
          control={
            <ChoiceField
              id="submit-shortcut"
              path="terminal.extraSubmitKey"
              value={terminal.extraSubmitKey}
              options={[
                ['none', 'Enter only'],
                ['cmd-enter', 'Also Cmd+Enter'],
              ]}
            />
          }
        />
        <SettingRow
          icon={TextCursorInput}
          title="Prompt Newline"
          description="The key that inserts a newline instead of submitting"
          htmlFor="newline-shortcut"
          control={
            <ChoiceField
              id="newline-shortcut"
              path="terminal.newlineKey"
              value={terminal.newlineKey}
              options={[
                ['native', "The agent's own"],
                ['shift-enter', 'Shift+Enter'],
              ]}
            />
          }
        />
        <SettingRow
          icon={Keyboard}
          title="Keyboard Shortcuts"
          description="Customize keybindings for Mesa actions"
          control={
            <Button size="sm" variant="secondary" onClick={props.onShortcuts}>
              Customize
            </Button>
          }
        />
      </SettingSection>
    </>
  );
}
