import { type Href, router } from 'expo-router';
import ChevronRight from 'lucide-react-native/icons/chevron-right';
import { Pressable, View } from 'react-native';
import { StateDot } from '@/components/StateDot';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';

/** A row of a bot's page: its state's dot, what it is, and where it opens, if anywhere. */
export function TargetRow({
  color,
  title,
  detail,
  target,
}: {
  color: string;
  title: string;
  detail?: string;
  target?: Href;
}) {
  return (
    <Pressable
      disabled={!target}
      accessibilityRole={target ? 'button' : 'text'}
      onPress={() => target && router.push(target)}
      className="min-h-14 flex-row items-center gap-3 px-4 py-3 focus:outline-2 focus:outline-ring active:bg-accent disabled:bg-muted"
    >
      <StateDot color={color} />
      <View className="flex-1 gap-0.5">
        <Text>{title}</Text>
        {detail ? <Text variant="muted">{detail}</Text> : null}
      </View>
      {target ? <Icon as={ChevronRight} className="size-4 text-muted-foreground" /> : null}
    </Pressable>
  );
}
