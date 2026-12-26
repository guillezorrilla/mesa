import type { Config } from '@mesa/core';
import { linkQr, PHONE_BETA_URL } from '@mesa/core/browser';
import { ArrowUpRight } from 'lucide-react';
import { useState } from 'react';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Button } from '@/components/ui/button';
import {
  DIALOG_WIDTH,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';

const FORM_QR = `data:image/svg+xml;utf8,${encodeURIComponent(linkQr(PHONE_BETA_URL).svg)}`;

/**
 * The one-time offer of the iPhone app's TestFlight beta, on the first launch after the update
 * that brings it or once onboarding is over: shown while `onboarding.phoneBeta` is pending and
 * the profile has no paired phone. Closing it, or going to Settings > Phone, writes `dismissed`,
 * so it never comes back; opening the form keeps it up for the pairing step.
 */
export function PhoneBetaOffer(props: {
  config: Config | undefined;
  /** False while onboarding, loading, or another dialog is up. */
  allowed: boolean;
  onChanged: () => void;
  onPhoneSettings: () => void;
}) {
  const run = useRun();
  const [closed, setClosed] = useState(false);
  const onboarding = props.config?.onboarding;
  if (
    closed ||
    !props.allowed ||
    onboarding?.phoneBeta !== 'pending' ||
    onboarding.status === 'active'
  )
    return null;
  const dismiss = async () => {
    setClosed(true);
    if (await run('config.set', { path: 'onboarding.phoneBeta', value: 'dismissed' }))
      props.onChanged();
  };
  return (
    <PhoneBetaDialog
      onClose={() => void dismiss()}
      onPhoneSettings={() => {
        void dismiss();
        props.onPhoneSettings();
      }}
    />
  );
}

function PhoneBetaDialog(props: { onClose: () => void; onPhoneSettings: () => void }) {
  const status = useCommand('phone.status');
  // Waits for the status, so a paired profile never sees it flash.
  if (!status.data || status.data.paired) return null;
  return (
    <Dialog open onOpenChange={(open) => !open && props.onClose()}>
      <DialogContent
        data-testid="phone-beta-dialog"
        className={cn('gap-0 overflow-hidden p-0', DIALOG_WIDTH.medium)}
      >
        <div className="grid sm:grid-cols-[1fr_auto]">
          <div className="flex min-w-0 flex-col gap-6 p-6">
            <DialogHeader>
              <DialogTitle>Mesa is on your iPhone</DialogTitle>
              <DialogDescription>
                Follow your sessions, answer their questions, review pull requests and get a push
                when an agent needs you, away from your Mac. It is a TestFlight beta.
              </DialogDescription>
            </DialogHeader>
            <ol className="grid gap-5">
              <NumberedStep
                n={1}
                title="Request an invite"
                line="Send your email and TestFlight invites you to the beta."
              />
              <NumberedStep
                n={2}
                title="Pair it with this Mac"
                line="Install the app from the invite, then press Pair phone in Settings > Phone and scan the QR code with it."
              >
                <div>
                  <Button size="sm" variant="outline" onClick={props.onPhoneSettings}>
                    Open Settings &gt; Phone
                  </Button>
                </div>
              </NumberedStep>
            </ol>
          </div>
          <figure className="flex flex-col items-center justify-center gap-3 border-t bg-muted/40 p-6 sm:border-t-0 sm:border-l">
            <img
              alt="QR code that opens the TestFlight invite form"
              src={FORM_QR}
              className="size-36 rounded-md bg-white p-1.5 shadow-xs"
            />
            <figcaption className="max-w-36 text-center text-xs text-muted-foreground">
              Scan with your iPhone's camera to request the invite there
            </figcaption>
          </figure>
        </div>
        <DialogFooter className="flex-row justify-end border-t px-6 py-4">
          <Button variant="outline" onClick={props.onClose}>
            Not now
          </Button>
          <Button asChild>
            <a data-first-focus href={PHONE_BETA_URL} target="_blank" rel="noopener noreferrer">
              Request TestFlight access <ArrowUpRight aria-hidden />
            </a>
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
