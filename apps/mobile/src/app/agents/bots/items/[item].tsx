import { useLocalSearchParams } from 'expo-router';
import { ItemScreen } from '@/features/bots/item/ItemScreen';

/** One item of a bot, `/agents/bots/items/<item>`: from its bot, or from Needs you. */
export default function Item() {
  const { item, mac, need } = useLocalSearchParams<{ item: string; mac: string; need?: string }>();
  return <ItemScreen id={item} mac={mac} need={need} />;
}
