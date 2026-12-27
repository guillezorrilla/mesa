import type { ReactNode } from 'react';
import { View } from 'react-native';
import { Separator } from '@/components/ui/separator';
import { cn } from '@/lib/utils';

/**
 * One row's part of a card group, for a list that renders its rows one by one: the card's edges
 * and round corners on the first and last, a hairline between rows. Rows that are all there at
 * once go in a CardGroup.
 */
export function CardSlice({
  first,
  last,
  className,
  children,
}: {
  first: boolean;
  last: boolean;
  className?: string;
  children: ReactNode;
}) {
  return (
    <View
      className={cn(
        'overflow-hidden border-x border-border bg-card',
        first && 'rounded-t-xl border-t',
        last && 'rounded-b-xl border-b',
        className,
      )}
    >
      {first ? null : <Separator className="ml-4 w-auto" />}
      {children}
    </View>
  );
}
