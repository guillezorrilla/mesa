import type { BotMode } from '@mesa/core';
import { AGENT_LABELS } from '@mesa/core/browser';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { Muted } from '@/components/text/Muted';
import { botLabel } from '../../../botName';
import { MODES, widened } from '../../../edit/modes';
import { Waits, WidenWarning } from '../../../edit/SettingLine';
import { useAgentBots } from '../../../useAgentBots';
import type { PageProps } from '../settingsWork';

/** What the bot may do without asking: each mode with what it means. */
export function PermissionsPage({ work, draft }: PageProps) {
  const mode = draft.words.permissionMode as BotMode;
  const label = botLabel(work.bot.name);
  const [title, text] = widened(label, mode);
  const { agent } = work.bot;
  const read = useAgentBots(agent)?.read;
  const notes = [
    read?.why && `It cannot start: ${read.why}`,
    read?.note,
    read?.chatOnly && `On ${AGENT_LABELS[agent]} its sessions always open as a Chat`,
  ];
  const noRead = mode !== 'read' && read?.why;
  return (
    <div className="space-y-3">
      <Muted>What {label} and its workers may do without asking you.</Muted>
      <ChoiceCards<BotMode>
        label="Permission mode"
        value={mode}
        choices={MODES.map(([id, name, line]) => [
          id,
          name,
          id === 'read' && noRead ? `Not offered here: ${noRead}.` : line,
        ])}
        off={noRead ? ['read'] : []}
        onChange={(permissionMode) => draft.edit({ permissionMode })}
      />
      {draft.waits('permissionMode') && <Waits />}
      {mode === 'read' &&
        notes.map(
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
    </div>
  );
}
