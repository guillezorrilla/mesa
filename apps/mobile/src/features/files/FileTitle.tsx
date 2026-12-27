import { Stack } from 'expo-router';
import type { ComponentProps } from 'react';
import { pathParts } from '@/lib/pathParts';

type Options = Exclude<
  ComponentProps<typeof Stack.Screen>['options'],
  undefined | ((...a: never) => unknown)
>;

/** The file screen's bar: the file's name, a button at its right, and while editing its Cancel at the left. */
export function FileTitle({
  path,
  left,
  right,
}: {
  path: string;
  left?: Options['headerLeft'];
  right?: Options['headerRight'];
}) {
  return (
    <Stack.Screen
      options={{
        title: pathParts(path).name,
        headerLeft: left,
        headerRight: right,
        // Leaving while editing goes by Cancel, which asks before it drops what was typed.
        headerBackVisible: !left,
        gestureEnabled: !left,
      }}
    />
  );
}
