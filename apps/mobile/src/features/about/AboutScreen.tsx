import * as Application from 'expo-application';
import * as Updates from 'expo-updates';
import { View } from 'react-native';
import { CardGroup } from '@/components/CardGroup';
import { InfoRow } from '@/components/InfoRow';
import { Screen } from '@/components/Screen';
import { aboutRows } from './aboutRows';

/** The app's version, build, runtime and running update. */
export function AboutScreen() {
  const rows = aboutRows({
    version: Application.nativeApplicationVersion,
    build: Application.nativeBuildVersion,
    runtimeVersion: Updates.runtimeVersion,
    channel: Updates.channel,
    updateId: Updates.updateId,
    embedded: Updates.isEmbeddedLaunch,
  });
  return (
    <Screen>
      <CardGroup>
        {rows.map((row) => (
          <View key={row.label} className="px-4 py-1">
            <InfoRow label={row.label} value={row.value} />
          </View>
        ))}
      </CardGroup>
    </Screen>
  );
}
