import UserRound from 'lucide-react-native/icons/user-round';
import type { ReactNode } from 'react';
import { View } from 'react-native';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';

/** Keep the reference readable while long project and owner names yield space. */
export function WorkMetadata({
  reference,
  project,
  person,
  mine,
  children,
}: {
  reference: string;
  project?: string;
  person?: string;
  mine?: boolean;
  children?: ReactNode;
}) {
  const tone = mine ? 'text-state-working' : 'text-muted-foreground';
  return (
    <View className="flex-row items-center gap-1.5">
      {project ? (
        <Text numberOfLines={1} className="shrink text-sm text-muted-foreground">
          {project}
        </Text>
      ) : null}
      <Text
        numberOfLines={1}
        ellipsizeMode="head"
        className="max-w-[40%] font-mono text-xs text-muted-foreground"
      >
        {reference}
      </Text>
      {person ? (
        <>
          <Icon as={UserRound} className={cn('ml-1 size-3.5', tone)} />
          <Text numberOfLines={1} className={cn('shrink text-sm', tone)}>
            {person}
          </Text>
        </>
      ) : null}
      {children}
    </View>
  );
}
