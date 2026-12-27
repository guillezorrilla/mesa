import { Stack, useLocalSearchParams } from 'expo-router';
import { AutomationsScreen } from '@/features/automations/AutomationsScreen';

export default function Automation() {
  const { name } = useLocalSearchParams<{ name: string }>();
  return (
    <>
      <Stack.Screen options={{ title: name }} />
      <AutomationsScreen name={name} />
    </>
  );
}
