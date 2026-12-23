import { Copy, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { WorkspaceBar } from '@/components/status/WorkspaceBar';
import { Button } from '@/components/ui/button';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { CommandError } from '@/lib/calls/useCommand';
import { unusable } from './company';

/**
 * Over the workspace while the company's settings for Mesa cannot be used (ADR-0043): nothing new
 * starts then, and what runs goes on. The details are for the IT team, who can mend it.
 */
export function ManagedBar(props: {
  error: CommandError | undefined;
  busy: boolean;
  onCheck: () => void;
}) {
  const { clipboard } = usePlatform();
  const [copied, setCopied] = useState(false);
  const { error } = props;
  if (!error || !unusable(error)) return null;
  const details = [
    'Mesa cannot use the settings your device management delivers to this Mac.',
    error.message,
    'File: /Library/Managed Preferences/com.guillezorrilla.mesa.plist',
    'More: mesa doctor --json, the check named managed',
  ].join('\n');
  return (
    <WorkspaceBar
      label="Company settings"
      testId="managed-bar"
      icon={TriangleAlert}
      title="Ask your IT team to fix Mesa's settings."
      text="Mesa cannot use them, so you cannot start a session. What is running keeps running."
      detail={error.message}
    >
      <Button size="sm" onClick={() => void clipboard.write(details).then(() => setCopied(true))}>
        <Copy aria-hidden /> {copied ? 'Copied' : 'Copy details for IT'}
      </Button>
      <Button size="sm" variant="outline" disabled={props.busy} onClick={props.onCheck}>
        Check again
      </Button>
    </WorkspaceBar>
  );
}
