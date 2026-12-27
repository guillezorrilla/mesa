import type { PhonePairing } from '@mesa/core/phone';
import { router } from 'expo-router';
import Monitor from 'lucide-react-native/icons/monitor';
import { Suspense } from 'react';
import { Alert, View } from 'react-native';
import { BusyLine } from '@/components/BusyLine';
import { CardGroup } from '@/components/CardGroup';
import { InfoRow } from '@/components/InfoRow';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { macLabel } from '../mac/macLabel';
import { useMacPath } from '../mac/useMacPath';
import { usePushRegistration } from '../push/usePushRegistration';
import { MacPathRow } from './MacPathRow';
import { MacSeenLine } from './MacSeenLine';
import { UnpairButton } from './UnpairButton';
import { useMacInfo } from './useMacInfo';
import { usePairing } from './usePairing';

/**
 * One paired Mac: its name, when it last checked in, the path to it, its pairing, Check again and
 * Unpair, which ends this pairing alone. Registers this phone for that Mac's pushes.
 */
export function MacCard({ pairing }: { pairing: PhonePairing }) {
  usePushRegistration(pairing);
  const { forget } = usePairing();
  const { info, refresh, checking } = useMacInfo(pairing);
  const name = macLabel(pairing);
  const path = useMacPath(pairing.pairingId);
  const unpair = () =>
    forget(pairing.pairingId).catch(() =>
      Alert.alert(
        'Unpairing incomplete',
        'Your phone could not remove all local data. Try Unpair again.',
      ),
    );
  return (
    <CardGroup>
      <View className="gap-2 px-4 py-3">
        <View className="flex-row items-center gap-2.5">
          <Icon as={Monitor} className="size-5 text-state-idle" />
          <Text numberOfLines={1} className="flex-1 text-lg font-semibold">
            {name}
          </Text>
        </View>
        <Suspense fallback={<BusyLine label="Asking the broker..." />}>
          <MacSeenLine info={info} />
        </Suspense>
      </View>
      {path ? (
        <View className="px-4">
          <MacPathRow
            path={path}
            onPress={() =>
              router.push({ pathname: '/connection', params: { mac: pairing.pairingId } })
            }
          />
        </View>
      ) : null}
      <View className="gap-2 px-4 py-3">
        <InfoRow label="Pairing" value={pairing.pairingId} />
        <View className="flex-row gap-2 pt-1">
          <Button size="sm" variant="secondary" disabled={checking} onPress={refresh}>
            <Text>{checking ? 'Checking...' : 'Check again'}</Text>
          </Button>
          <UnpairButton name={name} onUnpair={unpair} />
        </View>
      </View>
    </CardGroup>
  );
}
