import { router, useNavigation } from 'expo-router';
import { useTransition } from 'react';
import { Alert } from 'react-native';
import { tryCall } from '../mac/tryCall';
import { useMac } from '../mac/useMac';

/** Read the current revision only on explicit request. The recorded edit can outlive the file. */
export function useOpenEdit(id: string, path: string) {
  const link = useMac();
  const navigation = useNavigation();
  const [pending, start] = useTransition();
  const open = () =>
    start(async () => {
      const { result, error } = await tryCall(link, () => link.call({ method: 'changes', id }));
      if (!navigation.isFocused()) return;
      if (!result) return Alert.alert('Could not read the changes', error);
      // Some agents record absolute paths. Never guess between two matching suffixes.
      const matches = result.files.filter((file) =>
        path.startsWith('/')
          ? path.endsWith(`/${file.path}`)
          : path === file.path || path === `./${file.path}`,
      );
      if (matches.length > 1) {
        router.push({ pathname: '/agents/changes/[id]', params: { id, mac: link.pairingId } });
        return;
      }
      const [file] = matches;
      if (!file) return Alert.alert('No current diff for this file', path);
      router.push({
        pathname: '/agents/diff',
        params: { id, mac: link.pairingId, path: file.path, rev: file.rev },
      });
    });
  return { open, pending };
}
