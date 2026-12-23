import type { ShareConnected, ShareGuide } from '@mesa/core';
import { CircleAlert, CircleCheck } from 'lucide-react';
import { CopyField } from '@/components/CopyField';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { StepFoot } from '@/components/StepFoot';

/** What the try of the bucket found, and what is left to add by hand in one with rules of its own. */
export function DoneStep(props: {
  connected: ShareConnected;
  guide: ShareGuide;
  /** Set up for a company: this person's own shares stay where they are. */
  company?: boolean;
  onDone: () => void;
}) {
  const { connected, guide } = props;
  const { tested } = connected;
  const browser = tested.checks.some(({ check, ok }) => check === 'cors' && ok);
  const lines: readonly (readonly [boolean, string])[] = [
    [true, 'Mesa saved, read and deleted a test file'],
    // Cloudflare's public addresses are others than the one Mesa has.
    [
      true,
      guide.provider === 'r2'
        ? 'Public access is off at Cloudflare unless you turn it on'
        : 'Nobody else can open the bucket',
    ],
    [
      browser,
      browser ? 'A link opens in a browser' : 'Links open in Mesa, but not yet in a browser',
    ],
  ];
  return (
    <>
      <ul className="grid gap-2 rounded-lg border px-4 py-3 text-sm" data-testid="bucket-works">
        {lines.map(([ok, text]) => (
          <li key={text} data-ok={ok} className="flex items-start gap-2">
            {ok ? (
              <CircleCheck aria-hidden className="mt-0.5 size-4 shrink-0 text-state-idle" />
            ) : (
              <CircleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
            )}
            {text}
          </li>
        ))}
      </ul>
      {!browser && (
        <div className="grid gap-2">
          <Muted>
            The bucket's browser rules (CORS) do not name Mesa's page. Add this to them at{' '}
            {guide.label}, and keep the ones that are there:
          </Muted>
          <CopyField multiline testId="bucket-cors" value={tested.corsRule} />
        </div>
      )}
      {tested.deleteRule && <Muted>{tested.deleteRule}</Muted>}
      <Muted>
        {!props.company &&
          `New shares go to ${connected.bucket?.bucket}. Links you already sent keep working. `}
        To be warned before costs grow, set{' '}
        <ExternalLink href={guide.alert.url} className="text-foreground underline">
          {guide.alert.label}
        </ExternalLink>
        .
      </Muted>
      <StepFoot next="Done" onNext={props.onDone} />
    </>
  );
}
