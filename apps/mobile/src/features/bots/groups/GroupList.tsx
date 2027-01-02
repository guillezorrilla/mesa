import type { PhoneBotGroup } from '@mesa/core/phone';
import { router } from 'expo-router';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import Users from 'lucide-react-native/icons/users';
import { Pressable, View } from 'react-native';
import { CardGroup } from '@/components/CardGroup';
import { GroupHeader } from '@/components/GroupHeader';
import { Badge } from '@/components/ui/badge';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import type { OnMac } from '../../sessions/agentRows';
import { groupLine } from './groupLook';

/** The groups of bots on the Agents tab, each opening its chat. */
export function GroupList({
  groups,
  macName,
}: {
  groups: OnMac<PhoneBotGroup>[];
  macName?: (id: string) => string | undefined;
}) {
  if (!groups.length) return null;
  return (
    <View>
      <GroupHeader title="Groups" count={groups.length} />
      <View className="mx-3">
        <CardGroup>
          {groups.map(({ mac, needsYou, ...group }) => {
            const line = [macName?.(mac), groupLine(group)].filter(Boolean).join(' · ');
            return (
              <Pressable
                key={`${mac}:${group.id}`}
                accessibilityRole="button"
                accessibilityLabel={`${group.name}, ${line}, Needs you, ${needsYou}`}
                onPress={() =>
                  router.push({
                    pathname: '/agents/bots/groups/[group]',
                    params: { group: group.id, mac },
                  })
                }
                className="min-h-16 flex-row items-center gap-3 px-4 py-3 active:bg-accent"
              >
                <View className="size-8 items-center justify-center rounded-full bg-muted">
                  <Icon as={Users} className="size-5 text-muted-foreground" />
                </View>
                <View className="flex-1 gap-0.5">
                  <Text numberOfLines={1} className="font-medium">
                    {group.name}
                  </Text>
                  <Text numberOfLines={1} variant="muted">
                    {line}
                  </Text>
                </View>
                {needsYou > 0 ? (
                  <Badge>
                    <Text className="tabular-nums">{needsYou}</Text>
                  </Badge>
                ) : null}
                <Icon as={ChevronRight} className="size-4 text-muted-foreground" />
              </Pressable>
            );
          })}
        </CardGroup>
      </View>
    </View>
  );
}
