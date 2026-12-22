import { Copy, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { usePlatform } from '@/lib/MesaRoot';
import type { CommandError } from '@/lib/useCommand';

/** Whether a command was refused because the company's settings cannot be used. */
export const unusable = (error: CommandError | undefined) => error?.code === 'managed_invalid';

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
    <section
      aria-label="Company settings"
      data-testid="managed-bar"
      className="flex shrink-0 items-center gap-3 border-b bg-state-waiting/10 px-4 py-2 text-sm"
    >
      <TriangleAlert aria-hidden className="size-4 shrink-0 text-state-waiting" />
      <div role="status" className="min-w-0 flex-1">
        <p>
          <span className="font-medium">Ask your IT team to fix Mesa's settings.</span>{' '}
          <span className="text-muted-foreground">
            Mesa cannot use them, so you cannot start a session. What is running keeps running.
          </span>
        </p>
        <p className="break-words text-xs text-muted-foreground">{error.message}</p>
      </div>
      <Button size="sm" onClick={() => void clipboard.write(details).then(() => setCopied(true))}>
        <Copy aria-hidden /> {copied ? 'Copied' : 'Copy details for IT'}
      </Button>
      <Button size="sm" variant="outline" disabled={props.busy} onClick={props.onCheck}>
        Check again
      </Button>
    </section>
  );
}
