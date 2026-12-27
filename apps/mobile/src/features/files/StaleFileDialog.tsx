import * as Clipboard from 'expo-clipboard';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Text } from '@/components/ui/text';

/** What to do with an edit of a file that changed on the Mac meanwhile: nothing was saved. */
export function StaleFileDialog({
  open,
  text,
  onReload,
  onKeep,
}: {
  open: boolean;
  text: string;
  onReload: () => void;
  onKeep: () => void;
}) {
  const [copied, setCopied] = useState<string>();
  const copy = async () => {
    await Clipboard.setStringAsync(text);
    setCopied(text);
  };
  return (
    <Dialog open={open} onOpenChange={(to) => !to && onKeep()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>This file or its checkout changed</DialogTitle>
          <DialogDescription>
            Nothing was saved. Opening the latest version from the session's current checkout
            replaces your draft once the file loads.
          </DialogDescription>
        </DialogHeader>
        <Button onPress={copy}>
          <Text>{copied === text ? 'Copied' : 'Copy my text'}</Text>
        </Button>
        <Button variant="secondary" onPress={onReload}>
          <Text>Open the new version</Text>
        </Button>
        <Button variant="outline" onPress={onKeep}>
          <Text>Keep editing</Text>
        </Button>
      </DialogContent>
    </Dialog>
  );
}
