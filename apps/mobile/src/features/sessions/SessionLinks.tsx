import { router } from 'expo-router';
import FolderOpen from 'lucide-react-native/icons/folder-open';
import GitBranch from 'lucide-react-native/icons/git-branch';
import GitCompare from 'lucide-react-native/icons/git-compare';
import { View } from 'react-native';
import { Button } from '@/components/ui/button';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { useMac } from '../mac/useMac';

const workspace = [
  { label: 'Files', icon: FolderOpen, pathname: '/agents/files/[id]' },
  { label: 'Git', icon: GitBranch, pathname: '/agents/git/[id]' },
] as const;
const links = [
  { label: 'Changes', icon: GitCompare, pathname: '/agents/changes/[id]' },
  ...workspace,
] as const;

/** The same workspace at the top of Chat and within reach while writing. */
export function SessionLinks({ id, compact = false }: { id: string; compact?: boolean }) {
  const { pairingId } = useMac();
  return (
    <View className={compact ? 'flex-1 flex-row items-center' : 'flex-row gap-2'}>
      {(compact ? workspace : links).map((link) => (
        <Button
          key={link.label}
          variant={compact ? 'ghost' : 'secondary'}
          size="sm"
          accessibilityLabel={link.label}
          className={compact ? 'min-h-11 min-w-11 shrink px-2' : 'flex-1'}
          onPress={() => router.push({ pathname: link.pathname, params: { id, mac: pairingId } })}
        >
          <Icon as={link.icon} className="size-4" />
          <Text numberOfLines={1} className="shrink text-sm">
            {link.label}
          </Text>
        </Button>
      ))}
    </View>
  );
}
