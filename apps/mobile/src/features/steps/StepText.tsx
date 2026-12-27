import { Fragment, use, useState } from 'react';
import { Pressable, ScrollView, View } from 'react-native';
import { Text } from '@/components/ui/text';
import { cn } from '@/lib/utils';
import { shownText } from './stepWords';

/**
 * A step read once on expansion. Input and output share the preview and full text controls.
 */
export function StepText({
  read,
  edit,
}: {
  edit: boolean;
  read: Promise<{ text: string; input?: string } | { error: string }>;
}) {
  const answer = use(read);
  const [input, setInput] = useState(false);
  const [all, setAll] = useState(false);
  if ('error' in answer) return <Text className="text-sm text-destructive">{answer.error}</Text>;
  const patch = edit && !input;
  const shown = shownText(input ? (answer.input ?? '') : answer.text, all, patch);
  return (
    <View className="gap-1.5">
      {answer.input ? (
        <View className="flex-row gap-1">
          {['Input', edit ? 'Patch' : 'Output'].map((label) => (
            <Pressable
              key={label}
              accessibilityRole="button"
              accessibilityState={{ selected: input === (label === 'Input') }}
              className="min-h-11 justify-center px-3"
              onPress={() => {
                setAll(false);
                setInput(label === 'Input');
              }}
            >
              <Text
                className={
                  input === (label === 'Input')
                    ? 'text-sm font-semibold'
                    : 'text-sm text-muted-foreground'
                }
              >
                {label}
              </Text>
            </Pressable>
          ))}
        </View>
      ) : null}
      <View className="overflow-hidden rounded-2xl border border-border bg-card">
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          contentContainerClassName="p-2.5"
        >
          <Text selectable className="font-mono text-xs leading-[17px]">
            {patch ? <EditPreview text={shown.text} /> : shown.text || 'No output.'}
          </Text>
        </ScrollView>
      </View>
      {shown.more || all ? (
        <Pressable
          onPress={() => setAll(!all)}
          accessibilityRole="button"
          className="min-h-11 justify-center self-start px-1 active:opacity-70"
        >
          <Text className="text-xs font-semibold">
            {all
              ? 'Show less'
              : `Show all, ${shown.more} more ${shown.more === 1 ? 'line' : 'lines'}`}
          </Text>
        </Pressable>
      ) : null}
    </View>
  );
}

/** Recorded hunks only carry signs and content. Keep the signs selectable, without invented line numbers. */
function EditPreview({ text }: { text: string }) {
  if (!text) return 'No recorded lines.';
  return text.split('\n').map((line, index) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: recorded patches can repeat lines.
    <Fragment key={index}>
      {index ? '\n' : ''}
      <Text
        className={cn(
          'font-mono text-xs leading-[17px]',
          line.startsWith('+') && 'bg-state-done/10 text-state-done',
          line.startsWith('-') && 'bg-state-failed/10 text-state-failed',
        )}
      >
        {line}
      </Text>
    </Fragment>
  ));
}
