import { useLocalSearchParams } from 'expo-router';
import { ScheduleScreen } from '@/features/bots/schedule/ScheduleScreen';

/** A bot's schedule, `/agents/bots/schedule/<bot>`. */
export default function Schedule() {
  const { bot, name } = useLocalSearchParams<{ bot: string; name: string }>();
  return <ScheduleScreen bot={bot} name={name} />;
}
