import { botLabel, type PhoneBot } from '@mesa/core/phone';
import { router } from 'expo-router';
import Bot from 'lucide-react-native/icons/bot';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import { Pressable, View } from 'react-native';
import { CardGroup } from '@/components/CardGroup';
import { GroupHeader } from '@/components/GroupHeader';
import { Badge } from '@/components/ui/badge';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import type { OnMac } from '../sessions/agentRows';

export function BotGroup({
  bots,
  macName,
}: {
  bots: OnMac<PhoneBot>[];
  macName?: (id: string) => string | undefined;
}) {
  if (!bots.length) return null;
  return (
    <View>
      <GroupHeader title="Bots" count={bots.length} />
      <View className="mx-3">
        <CardGroup>
          {bots.map(({ mac, id, name, purpose, needsYou }) => {
            const place = macName?.(mac);
            const title = botLabel(name);
            return (
              <Pressable
                key={`${mac}:${id}`}
                accessibilityRole="button"
                accessibilityLabel={[title, place, purpose, `Needs you, ${needsYou}`]
                  .filter(Boolean)
                  .join(', ')}
                onPress={() =>
                  router.push({ pathname: '/agents/bots/[bot]', params: { bot: id, mac } })
                }
                className="min-h-16 flex-row items-center gap-3 px-4 py-3 focus:outline-2 focus:outline-ring active:bg-accent"
              >
                <View className="size-8 items-center justify-center rounded-full bg-muted">
                  <Icon as={Bot} className="size-5 text-muted-foreground" />
                </View>
                <View className="flex-1 gap-0.5">
                  <Text numberOfLines={1} className="font-medium">
                    {title}
                  </Text>
                  {place ? <Text variant="muted">{place}</Text> : null}
                  {purpose ? (
                    <Text numberOfLines={1} variant="muted">
                      {purpose}
                    </Text>
                  ) : null}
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
