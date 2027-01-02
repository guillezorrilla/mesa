import { useLocalSearchParams } from 'expo-router';
import { MemoryScreen } from '@/features/bots/memory/MemoryScreen';

/** A bot's purpose and memory, `/agents/bots/memory/<bot>`. */
export default function Memory() {
  const { bot, name } = useLocalSearchParams<{ bot: string; name: string }>();
  return <MemoryScreen bot={bot} name={name} />;
}
