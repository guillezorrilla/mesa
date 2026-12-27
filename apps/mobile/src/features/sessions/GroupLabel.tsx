import { agentLabel } from '@mesa/core/phone';
import { View } from 'react-native';
import { AgentLogo } from '@/components/AgentLogo';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import type { ChatItem } from './chatItems';
import { groupLabel } from './labelText';

export function GroupLabel({ item, now, agent }: { item: ChatItem; now: number; agent?: string }) {
  const you = item.from === 'you';
  return (
    <View className={cn('flex-row items-center gap-2', you && 'self-end')}>
      {!you && agent ? <AgentLogo agent={agent} size={16} /> : null}
      <Text className="text-sm font-medium text-muted-foreground">
        {groupLabel(item.from, item.at, now, agent ? agentLabel(agent) : undefined)}
      </Text>
    </View>
  );
}
