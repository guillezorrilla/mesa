import type { PhoneBot } from '@mesa/core/phone';
import { View } from 'react-native';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { usePause } from './usePause';

/** Whether the bot works, and the button that pauses or resumes it. */
export function PauseRow({ bot, onDone }: { bot: PhoneBot; onDone: () => void }) {
  const { pending, toggle } = usePause(bot, onDone);
  const verb = bot.paused ? (pending ? 'Resuming...' : 'Resume') : pending ? 'Pausing...' : 'Pause';
  return (
    <View className="flex-row items-center gap-3 px-4 pt-3">
      <Text variant="muted" className="flex-1">
        {bot.paused ? 'Paused. Its rules and new messages wait.' : 'Active'}
      </Text>
      <Button size="sm" variant="outline" disabled={pending} onPress={toggle}>
        <Text>{verb}</Text>
      </Button>
    </View>
  );
}
