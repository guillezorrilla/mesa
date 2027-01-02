import { useLocalSearchParams } from 'expo-router';
import { GroupScreen } from '@/features/bots/groups/GroupScreen';

/** A group of bots, `/agents/bots/groups/<group>`. */
export default function Group() {
  const { group, mac } = useLocalSearchParams<{ group: string; mac: string }>();
  return <GroupScreen group={group} mac={mac} />;
}
