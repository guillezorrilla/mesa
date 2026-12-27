import type { MacPath } from '@mesa/core/phone';
import * as Clipboard from 'expo-clipboard';
import Check from 'lucide-react-native/icons/check';
import Copy from 'lucide-react-native/icons/copy';
import { useState } from 'react';
import { HeaderButton } from '@/components/HeaderButton';
import type { CallLog } from '../../mac/callLog';
import { callsText } from './callsText';

/** Copies the newest calls to a Mac as plain text, for a bug report. */
export function CopyCallsButton({ path, log }: { path: MacPath; log: CallLog }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    await Clipboard.setStringAsync(callsText(path, log.events()));
    setCopied(true);
  };
  return (
    <HeaderButton
      icon={copied ? Check : Copy}
      label={copied ? 'Copied' : 'Copy the newest calls'}
      onPress={copy}
    />
  );
}
