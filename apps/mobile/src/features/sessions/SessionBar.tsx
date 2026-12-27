import type { PhoneRow } from '@mesa/core/phone';
import { router } from 'expo-router';
import ChevronDown from 'lucide-react-native/icons/chevron-down';
import ChevronLeft from 'lucide-react-native/icons/chevron-left';
import type { ReactNode } from 'react';
import { Pressable, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { RoundButton } from '@/components/RoundButton';
import { StateDot } from '@/components/StateDot';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { useMac } from '../mac/useMac';
import { OfflineNote } from './OfflineNote';
import { rowTitle } from './rowTitle';
import { stateColor, stateWords } from './sessionState';

// Asked on the tap: read while rendering, it can be stale. A session opened alone goes to the list.
const back = () => (router.canGoBack() ? router.back() : router.replace('/agents'));

/**
 * A session's own top bar, opaque as orca's (MobileSessionHeader): back, its title over its state,
 * and its actions (`children`); `row` is missing while the session is read.
 */
export function SessionBar({
  row,
  children,
  leading,
  onTurns,
  readFailed,
}: {
  row?: PhoneRow;
  leading?: ReactNode;
  onTurns?: () => void;
  children?: ReactNode;
  /** A failed read already shows its own error in the body. */
  readFailed?: boolean;
}) {
  const { top } = useSafeAreaInsets();
  const link = useMac();
  const Center = onTurns ? Pressable : View;
  return (
    <View style={{ paddingTop: top }} className="border-b border-border bg-card">
      <View className="h-13 flex-row items-center gap-2 px-3">
        <View className="flex-row gap-2">
          <RoundButton icon={ChevronLeft} label="Back" onPress={back} />
          {leading}
        </View>
        {row ? (
          <Center
            className="min-h-11 flex-1 items-center justify-center"
            {...(onTurns
              ? {
                  accessibilityRole: 'button' as const,
                  accessibilityLabel: `${rowTitle(row.title)}, ${stateWords(row.state)}, jump to a turn`,
                  onPress: onTurns,
                }
              : {})}
          >
            <View className="flex-row items-center gap-1">
              <Text accessibilityRole="header" numberOfLines={1} className="shrink font-semibold">
                {rowTitle(row.title)}
              </Text>
              {onTurns ? <Icon as={ChevronDown} className="size-4 text-muted-foreground" /> : null}
            </View>
            <View className="flex-row items-center gap-1.5">
              <StateDot color={stateColor(row.state, row.unread)} className="size-2" />
              <Text numberOfLines={1} className="text-xs text-muted-foreground">
                {stateWords(row.state)}
              </Text>
            </View>
          </Center>
        ) : null}
        <View className="flex-row justify-end gap-2">{children}</View>
      </View>
      {readFailed ? null : <OfflineNote link={link} />}
    </View>
  );
}
