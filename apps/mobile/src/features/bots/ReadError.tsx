import { ErrorNote } from '@/components/ErrorNote';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';

/** Why a bot's page could not be read, over what was read before, and another try. */
export function ReadError({ text, again }: { text?: string; again: () => void }) {
  return (
    <>
      {text ? <ErrorNote text={text} /> : null}
      <Button variant="outline" onPress={again}>
        <Text>Try again</Text>
      </Button>
    </>
  );
}
