import { useLocalSearchParams } from 'expo-router';
import { BotScreen } from '@/features/bots/BotScreen';

export default function Bot() {
  const { bot, mac } = useLocalSearchParams<{ bot: string; mac: string }>();
  return <BotScreen id={bot} mac={mac} />;
}
