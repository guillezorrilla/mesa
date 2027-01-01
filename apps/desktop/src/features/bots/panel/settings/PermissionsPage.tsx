import type { BotMode } from '@mesa/core';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { botLabel } from '../../botName';
import { MODES, widened } from '../../edit/modes';
import { SettingLine, WidenWarning } from '../../edit/SettingLine';
import type { PageProps } from './SettingPage';

/** What the bot may do without asking. */
export function PermissionsPage({ work, draft }: PageProps) {
  const mode = draft.words.permissionMode as BotMode;
  const label = botLabel(work.bot.name);
  const [title, text] = widened(label, mode);
  return (
    <SettingLine
      label="What it may do without asking"
      hint={MODES.find(([each]) => each === mode)?.[2]}
      waits={draft.waits('permissionMode')}
      control={
        <SegmentedControl
          wide
          className="w-full"
          label="Permission mode"
          options={MODES.map(([each, name]) => [each, name] as const)}
          value={mode}
          onChange={(permissionMode) => draft.edit({ permissionMode })}
        />
      }
    >
      {draft.widens('permissionMode') && (
        <WidenWarning
          key={mode}
          bot={label}
          title={title}
          onAgree={draft.agree}
          onCancel={draft.cancel}
        >
          {text}
        </WidenWarning>
      )}
    </SettingLine>
  );
}
