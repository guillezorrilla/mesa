import { useLocalSearchParams } from 'expo-router';
import { ConnectionScreen } from '@/features/pairing/connection/ConnectionScreen';

/** How the line to one paired Mac is doing, `/connection?mac=<pairing>`, from its card. */
export default function Connection() {
  const { mac } = useLocalSearchParams<{ mac: string }>();
  return <ConnectionScreen mac={mac} />;
}
