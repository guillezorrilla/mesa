import type { MacPath } from '@mesa/core/phone';
import Cloud from 'lucide-react-native/icons/cloud';
import Network from 'lucide-react-native/icons/network';
import Wifi from 'lucide-react-native/icons/wifi';
import { View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { macPathText } from '../../mac/macPathText';

const ICONS = { lan: Wifi, tailscale: Network, relay: Cloud } as const;

/** A path to a Mac as its mark and name: direct on its network, or the relay. */
export function MacPathLabel({ path }: { path: MacPath }) {
  const { label, spoken } = macPathText(path);
  const tone = path === 'relay' ? 'text-muted-foreground' : 'text-state-idle';
  return (
    <View accessible accessibilityLabel={spoken} className="flex-row items-center gap-1.5">
      <Icon as={ICONS[path]} className={cn('size-4', tone)} />
      <Text className={cn('text-sm font-medium', tone)}>{label}</Text>
    </View>
  );
}
