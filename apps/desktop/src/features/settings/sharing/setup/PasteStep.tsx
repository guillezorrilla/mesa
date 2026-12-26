import type { ShareGuide } from '@mesa/core';
import { LockKeyhole } from 'lucide-react';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Textarea } from '@/components/ui/textarea';
import { StepFoot } from './StepFoot';
import type { BucketSetupState } from './useBucketSetup';
import { WrongNote } from './WrongNote';

/** One field for all the provider showed. It is never readable here, and empties once it is saved. */
export function PasteStep(props: { setup: BucketSetupState; guide: ShareGuide }) {
  const { setup, guide } = props;
  const { wrong } = setup;
  return (
    <form
      className="space-y-4"
      onSubmit={(event) => {
        event.preventDefault();
        if (!setup.busy) void setup.connect();
      }}
    >
      <Muted>
        {guide.terminal
          ? `The last line ${guide.terminal.name} printed. It starts with mesa-bucket.`
          : 'Copy everything on the page with the key and paste it here. Mesa finds what it needs.'}
      </Muted>
      <Textarea
        id="bucket-paste"
        aria-label="Paste here"
        placeholder="Paste here"
        className="max-h-40 min-h-16 font-mono text-xs [-webkit-text-security:disc] placeholder:[-webkit-text-security:none]"
        value={setup.paste}
        autoComplete="off"
        spellCheck={false}
        disabled={setup.busy}
        aria-invalid={Boolean(wrong)}
        onChange={(event) => setup.setPaste(event.target.value)}
      />
      {wrong && <WrongNote wrong={wrong} />}
      <Muted size="xs" className="flex items-center gap-1.5">
        <LockKeyhole aria-hidden className="size-3.5" /> The key goes into this Mac's Keychain and
        nowhere else.
      </Muted>
      {setup.busy && (
        <Working>
          Mesa tries the bucket with a small file. A new key can take a minute to work.
        </Working>
      )}
      <StepFoot
        onBack={() => setup.go('make', Math.max(0, guide.steps.length - 1))}
        next={setup.busy ? 'Checking...' : wrong?.reason === 'public' ? 'Check again' : 'Connect'}
        disabled={!setup.paste.trim()}
        busy={setup.busy}
      />
    </form>
  );
}
