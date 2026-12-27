import { Children, type ReactNode } from 'react';
import { View } from 'react-native';
import { CardSlice } from './CardSlice';

/** Rows on one card with a hairline between them; draws nothing with no row to show. */
export function CardGroup({ children }: { children: ReactNode }) {
  const rows = Children.toArray(children);
  if (!rows.length) return null;
  return (
    <View>
      {rows.map((row, index) => (
        // toArray keys every row, by its own key where it has one.
        <CardSlice
          key={(row as { key?: string }).key ?? index}
          first={index === 0}
          last={index === rows.length - 1}
        >
          {row}
        </CardSlice>
      ))}
    </View>
  );
}
