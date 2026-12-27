import { Stack } from 'expo-router';
import { Screen } from '@/components/Screen';
import { Text } from '@/components/ui/text';
import { useMacPath } from '../../mac/useMacPath';
import { useMacs } from '../../mac/useMacs';
import { ConnectionBody } from './ConnectionBody';
import { CopyCallsButton } from './CopyCallsButton';

/** How the line to one paired Mac is doing, with Copy for a bug report in the bar. */
export function ConnectionScreen({ mac: id }: { mac: string }) {
  const mac = useMacs().find((one) => one.id === id);
  const path = useMacPath(id);
  if (!mac || !path)
    return (
      <Screen>
        <Text variant="muted">This Mac is no longer paired.</Text>
      </Screen>
    );
  return (
    <>
      <Stack.Screen
        options={{ headerRight: () => <CopyCallsButton path={path} log={mac.link.log} /> }}
      />
      <ConnectionBody name={mac.name} path={path} log={mac.link.log} />
    </>
  );
}
