import X from 'lucide-react-native/icons/x';
import type { ReactNode } from 'react';
import { Modal, Pressable, ScrollView, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { RoundButton } from '@/components/RoundButton';
import { Text } from '@/components/ui/text';

/** A sheet over the screen's foot: its title and Close, then its rows; a tap above it closes it. */
export function BottomSheet({
  title,
  open,
  onClose,
  children,
}: {
  title: string;
  open: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const { bottom } = useSafeAreaInsets();
  return (
    <Modal transparent visible={open} animationType="fade" onRequestClose={onClose}>
      <View className="flex-1 justify-end bg-black/50">
        <Pressable accessible={false} className="flex-1" onPress={onClose} />
        <View
          accessibilityViewIsModal
          onAccessibilityEscape={onClose}
          style={{ paddingBottom: bottom }}
          className="max-h-3/4 rounded-t-2xl border-t border-border bg-card"
        >
          <View className="flex-row items-center gap-2 px-4 pt-4 pb-2">
            <Text accessibilityRole="header" className="flex-1 text-xl font-semibold">
              {title}
            </Text>
            <RoundButton icon={X} label="Close" onPress={onClose} />
          </View>
          <ScrollView className="grow-0" contentContainerClassName="pb-4">
            {children}
          </ScrollView>
        </View>
      </View>
    </Modal>
  );
}
