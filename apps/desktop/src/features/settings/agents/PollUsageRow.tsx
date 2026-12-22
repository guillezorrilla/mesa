import { Gauge } from 'lucide-react';
import { Switch } from '@/components/ui/switch';
import { Held } from '../SetBy';
import { SettingRow } from '../SettingRow';
import { useSettings } from '../useSettings';

/** What each agent's poll sends, and where (ADR-0038). */
const SENDS = {
  claude:
    'Every 15 minutes while Mesa is in front, sends your Claude Code sign-in to api.anthropic.com for your limits, and nothing else. Off: only what sessions report.',
  codex:
    "Runs Codex's own app-server, which uses your Codex sign-in to read your limits and reset credits from OpenAI. Off: only what sessions report, and no reset.",
} as const;

/**
 * `usage.polling.<agent>` (#1355, B): first in its agent's section. Hiding the agent's status bar
 * chip does not stop polling; this does.
 */
export function PollUsageRow(props: { agent: keyof typeof SENDS }) {
  const { config, acting, save } = useSettings();
  const id = `usage-polling-${props.agent}`;
  return (
    <SettingRow
      icon={Gauge}
      title="Poll usage"
      description={SENDS[props.agent]}
      htmlFor={id}
      keywords="plan limits usage polling reset credits"
      control={
        <Held
          id={id}
          path={`usage.polling.${props.agent}`}
          value={config.usage.polling[props.agent] === 'on' ? 'On' : 'Off'}
        >
          <Switch
            id={id}
            checked={config.usage.polling[props.agent] === 'on'}
            disabled={acting}
            onCheckedChange={(on) => save(`usage.polling.${props.agent}`, on ? 'on' : 'off')}
          />
        </Held>
      }
    />
  );
}
