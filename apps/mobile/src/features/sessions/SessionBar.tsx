import type { PhoneRow } from '@mesa/core/phone';
import { router } from 'expo-router';
import ChevronLeft from 'lucide-react-native/icons/chevron-left';
import type { ReactNode } from 'react';
import { View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { RoundButton } from '@/components/RoundButton';
import { StateDot } from '@/components/StateDot';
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
  readFailed,
}: {
  row?: PhoneRow;
  leading?: ReactNode;
  children?: ReactNode;
  /** A failed read already shows its own error in the body. */
  readFailed?: boolean;
}) {
  const { top } = useSafeAreaInsets();
  const link = useMac();
  return (
    <View style={{ paddingTop: top }} className="border-b border-border bg-card">
      <View className="h-13 flex-row items-center gap-2 px-3">
        <View className="flex-row gap-2">
          <RoundButton icon={ChevronLeft} label="Back" onPress={back} />
          {leading}
        </View>
        {row ? (
          <View className="flex-1 items-center">
            <Text accessibilityRole="header" numberOfLines={1} className="font-semibold">
              {rowTitle(row.title)}
            </Text>
            <View className="flex-row items-center gap-1.5">
              <StateDot color={stateColor(row.state, row.unread)} className="size-2" />
              <Text numberOfLines={1} className="text-xs text-muted-foreground">
                {stateWords(row.state)}
              </Text>
            </View>
          </View>
        ) : null}
        <View className="flex-row justify-end gap-2">{children}</View>
      </View>
      {readFailed ? null : <OfflineNote link={link} />}
    </View>
  );
}
