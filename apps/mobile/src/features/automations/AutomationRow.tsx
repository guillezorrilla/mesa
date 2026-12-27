import { agentLabel, type PhoneAutomation, relativeAgo } from '@mesa/core/phone';
import { router } from 'expo-router';
import { Switch, View } from 'react-native';
import { AgentLogo } from '@/components/AgentLogo';
import { CardSlice } from '@/components/CardSlice';
import { ListRow } from '@/components/ListRow';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { STATUS } from './runStatus';
import { useAutomation } from './useAutomation';

type Props = {
  rule: PhoneAutomation;
  now: number;
  again: () => Promise<void>;
  position: { first: boolean; last: boolean } | undefined;
};

export function AutomationRow({ rule, now, again, position }: Props) {
  const { enabled, busy, toggle } = useAutomation(rule, again);
  if (!position) return null;
  const last = rule.runs[0];
  const result = last ? `${STATUS[last.status]} ${relativeAgo(last.at, now)}` : 'Never run';
  const agent = rule.agent ? agentLabel(rule.agent) : undefined;
  return (
    <CardSlice {...position} className="mx-3">
      <ListRow
        title={rule.name}
        accessibilityLabel={[rule.name, rule.when, agent, result].filter(Boolean).join(', ')}
        disabled={busy}
        onPress={() => router.push({ pathname: '/work/automation', params: { name: rule.name } })}
        accessory={
          <Switch
            accessibilityLabel={rule.name}
            hitSlop={8}
            value={enabled}
            disabled={busy}
            onValueChange={toggle}
          />
        }
      >
        <Text variant="muted">{rule.when}</Text>
        <View className="flex-row flex-wrap items-center gap-x-3 gap-y-1">
          {agent ? (
            <View className="max-w-full flex-row items-center gap-1">
              <AgentLogo agent={rule.agent ?? undefined} size={14} />
              <Text variant="muted" className="shrink">
                {agent}
              </Text>
            </View>
          ) : null}
          <Text
            variant="muted"
            className={cn(
              'tabular-nums',
              last?.status === 'failed' && 'text-state-failed',
              last?.status === 'pending' && 'text-state-waiting',
              last?.status === 'running' && 'text-state-working',
              last?.status === 'done' && 'text-state-done',
            )}
          >
            {result}
          </Text>
        </View>
      </ListRow>
    </CardSlice>
  );
}
