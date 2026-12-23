import { Tag } from 'lucide-react';
import { noNaming } from '@/features/organization/company';
import { ToggleField } from '../controls/ToggleField';
import { SetBy } from '../SetBy';
import { SettingRow } from '../SettingRow';
import { useSettings } from '../useSettings';

/** `sessions.autoName`: whether Mesa names a session no one has named, and where its messages go for it. */
export function AutoNameRow() {
  const { config, company } = useSettings();
  const id = 'sessions-auto-name';
  return (
    <SettingRow
      icon={Tag}
      title="Name sessions automatically"
      description="Mesa sends a session's first messages, or its ticket's title, to Anthropic through Claude Code, which answers with a short name. Sessions of other agents are named this way too. Off, a session shows the first line of its goal, or its id, until you name it."
      htmlFor={id}
      keywords="automatic auto name rename title haiku privacy anthropic"
      control={
        noNaming(company) ? (
          <SetBy id={id} value="Off" />
        ) : (
          <ToggleField id={id} path="sessions.autoName" checked={config.sessions.autoName} />
        )
      }
    />
  );
}
