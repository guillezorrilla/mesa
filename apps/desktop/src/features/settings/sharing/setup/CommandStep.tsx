import type { ShareGuide } from '@mesa/core';
import { ArrowUpRight, Check, Copy } from 'lucide-react';
import { useState } from 'react';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { NumberedStep } from '@/components/NumberedStep';
import { Button, buttonVariants } from '@/components/ui/button';
import { usePlatform } from '@/lib/MesaRoot';
import { StepFoot } from './StepFoot';
import type { BucketSetupState } from './useBucketSetup';

/** What the one command makes, in plain words, before it is copied, and where to paste it. */
export function CommandStep(props: { setup: BucketSetupState; guide: ShareGuide }) {
  const { setup, guide } = props;
  const { clipboard } = usePlatform();
  const [copied, setCopied] = useState(false);
  const [whole, setWhole] = useState(false);
  const { command, terminal } = guide;
  if (!command || !terminal) return null;
  return (
    <>
      <ul className="grid gap-2 rounded-lg border px-4 py-3 text-sm" data-testid="bucket-makes">
        {guide.makes.map((line) => (
          <li key={line} className="flex items-start gap-2">
            <Check aria-hidden className="mt-0.5 size-4 shrink-0 text-state-idle" /> {line}
          </li>
        ))}
      </ul>
      {guide.needs && <Muted size="xs">{guide.needs}</Muted>}
      <ol className="grid gap-4">
        <NumberedStep
          n={1}
          title="Copy the command"
          action={
            <Button
              size="sm"
              data-testid="bucket-copy"
              onClick={() => void clipboard.write(command).then(() => setCopied(true))}
            >
              {copied ? <Check aria-hidden /> : <Copy aria-hidden />} {copied ? 'Copied' : 'Copy'}
            </Button>
          }
        >
          <pre
            data-testid="bucket-command"
            className={
              whole
                ? 'max-h-64 overflow-auto rounded-md bg-muted/40 px-3 py-2 font-mono text-xs'
                : 'truncate rounded-md bg-muted/40 px-3 py-2 font-mono text-xs'
            }
          >
            {whole ? command : command.split('\n')[1]}
          </pre>
          <button
            type="button"
            aria-expanded={whole}
            className="w-fit text-xs text-muted-foreground underline hover:text-foreground"
            onClick={() => setWhole(!whole)}
          >
            {whole ? 'Show less' : 'Show the whole command'}
          </button>
        </NumberedStep>
        <NumberedStep
          n={2}
          title={`Paste it in ${terminal.name}`}
          line="It opens in your browser, where you sign in. Paste, then press Enter."
          action={
            <ExternalLink
              href={terminal.url}
              className={buttonVariants({ size: 'sm', variant: 'outline' })}
            >
              Open {terminal.name} <ArrowUpRight aria-hidden />
            </ExternalLink>
          }
        />
        <NumberedStep
          n={3}
          title="Copy the last line it prints"
          line="It starts with mesa-bucket. You paste it here next."
        />
      </ol>
      <Muted size="xs">{guide.undo}</Muted>
      <StepFoot
        onBack={() => setup.go('name')}
        next="I have the line"
        quiet
        onNext={() => setup.go('paste')}
      />
    </>
  );
}
