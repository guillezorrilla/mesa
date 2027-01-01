import type { BotMode } from '@mesa/core';
import { AGENT_LABELS } from '@mesa/core/browser';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Muted } from '@/components/text/Muted';
import { botLabel } from '../../botName';
import { MODES, widened } from '../../edit/modes';
import { SettingLine, WidenWarning } from '../../edit/SettingLine';
import { useAgentBots } from '../../useAgentBots';
import type { PageProps } from './SettingPage';

/** What the bot may do without asking. */
export function PermissionsPage({ work, draft }: PageProps) {
  const mode = draft.words.permissionMode as BotMode;
  const label = botLabel(work.bot.name);
  const [title, text] = widened(label, mode);
  const { agent } = work.bot;
  const read = useAgentBots(agent)?.read;
  const modes = MODES.filter(([each]) => each !== 'read' || each === mode || !read?.why);
  const notes =
    mode === 'read'
      ? [
          read?.why && `It cannot start: ${read.why}`,
          read?.note,
          read?.chatOnly && `On ${AGENT_LABELS[agent]} its sessions always open as a Chat`,
        ]
      : [read?.why && `Read only is not offered: ${read.why}`];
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
          options={modes.map(([each, name]) => [each, name] as const)}
          value={mode}
          onChange={(permissionMode) => draft.edit({ permissionMode })}
        />
      }
    >
      {notes.map(
        (note) =>
          note && (
            <Muted key={note} size="xs">
              {note}.
            </Muted>
          ),
      )}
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
