import { Text } from '@/components/ui/text';
import { useNow } from '@/lib/useNow';
import { updatedText } from './updatedText';

/** The age of what a screen shows from before (`at`), until the Mac's new answer lands. */
export function UpdatedLine({ at, className }: { at: number | undefined; className?: string }) {
  const now = useNow();
  if (at === undefined) return null;
  return (
    <Text variant="muted" className={className}>
      {updatedText(at, now)}
    </Text>
  );
}
