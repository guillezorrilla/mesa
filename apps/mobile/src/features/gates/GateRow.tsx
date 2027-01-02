import type { PhoneGate } from '@mesa/core/phone';
import { router } from 'expo-router';
import Signpost from 'lucide-react-native/icons/signpost';
import { Pressable, View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { itemTarget } from '../bots/botRows';
import type { OnMac } from '../sessions/agentRows';

/**
 * An open decision gate in Needs you: its question and task. It opens the page of the bot's item it is
 * on, which answers it too, or else the gate to decide.
 */
export function GateRow({ gate }: { gate: OnMac<PhoneGate> }) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`Decide: ${gate.question}, for task ${gate.task}`}
      onPress={() =>
        router.push(
          gate.item
            ? itemTarget(gate.mac, gate.item, gate.id)
            : { pathname: '/agents/gates/[id]', params: { id: gate.id, mac: gate.mac } },
        )
      }
      className="min-h-16 flex-row items-center gap-3 bg-card px-4 py-3 active:bg-accent"
    >
      <Icon as={Signpost} className="size-4 text-state-waiting" />
      <View className="flex-1 gap-0.5">
        <Text numberOfLines={2} className="font-semibold">
          {gate.question}
        </Text>
        <Text numberOfLines={1} variant="muted">
          Your decision, for {gate.task}
        </Text>
      </View>
    </Pressable>
  );
}
