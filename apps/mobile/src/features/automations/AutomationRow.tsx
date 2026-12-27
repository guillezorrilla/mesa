import { type PhoneAutomation, relativeAgo } from '@mesa/core/phone';
import { router } from 'expo-router';
import { Pressable, Switch, View } from 'react-native';
import { AgentLogo } from '@/components/AgentLogo';
import { Text } from '@/components/ui/text';
import { STATUS } from './runStatus';
import { useAutomation } from './useAutomation';

type Props = { rule: PhoneAutomation; now: number; again: () => Promise<void> };

export function AutomationRow({ rule, now, again }: Props) {
  const { enabled, busy, toggle } = useAutomation(rule, again);
  const last = rule.runs[0];
  return (
    <View className="flex-row items-center gap-3 pr-4">
      <Pressable
        accessibilityRole="button"
        onPress={() => router.push({ pathname: '/work/automation', params: { name: rule.name } })}
        className="flex-1 flex-row items-center gap-3 py-3 pl-4 active:bg-accent"
      >
        <View className="size-8 items-center justify-center rounded-lg bg-secondary">
          <AgentLogo agent={rule.agent ?? undefined} size={17} />
        </View>
        <View className="flex-1 gap-1">
          <Text className="font-medium">{rule.name}</Text>
          <Text variant="muted">{rule.when}</Text>
          <Text
            variant="muted"
            className={last?.status === 'failed' ? 'text-state-failed' : undefined}
          >
            {last ? `${STATUS[last.status]} ${relativeAgo(last.at, now)}` : 'Never run'}
          </Text>
        </View>
      </Pressable>
      <View className="min-h-12 justify-center">
        <Switch
          accessibilityLabel={rule.name}
          value={enabled}
          disabled={busy}
          onValueChange={toggle}
        />
      </View>
    </View>
  );
}
