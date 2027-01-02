import type { ReactNode } from 'react';
import { View } from 'react-native';
import { CardGroup } from '@/components/CardGroup';
import { Section } from '@/components/Section';
import { Text } from '@/components/ui/text';

/** A titled card of rows on a bot's page, with a line about them or why there are none. */
export function RowGroup({
  title,
  line,
  children,
}: {
  title: string;
  line?: string;
  children?: ReactNode;
}) {
  return (
    <Section title={title}>
      {line ? <Text variant="muted">{line}</Text> : null}
      <View>
        <CardGroup>{children}</CardGroup>
      </View>
    </Section>
  );
}
