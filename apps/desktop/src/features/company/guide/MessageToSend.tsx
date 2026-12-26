import { type ReactNode, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { usePlatform } from '@/lib/bridge/MesaRoot';

/** What to do on the left, and the message written for someone on the right. */
export function MessageToSend(props: { text: string | undefined; children: ReactNode }) {
  return (
    <div className="grid items-start gap-8 @4xl:grid-cols-2">
      <ol className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-6">{props.children}</ol>
      <div
        data-testid="company-message"
        className="whitespace-pre-wrap break-words rounded-xl bg-muted p-6 text-sm leading-relaxed"
      >
        {props.text ?? <Working>Writing it</Working>}
      </div>
    </div>
  );
}

export function CopyMessage(props: {
  text: string | undefined;
  disabled?: boolean;
  copied: boolean;
  onCopied: () => void;
}) {
  const { clipboard } = usePlatform();
  const [error, setError] = useState<string>();
  const { text, copied } = props;
  return (
    <div>
      <Button
        type="button"
        variant={copied || props.disabled ? 'outline' : 'default'}
        data-testid="company-copy"
        disabled={!text || props.disabled}
        onClick={() => {
          if (!text) return;
          setError(undefined);
          clipboard.write(text).then(props.onCopied, () => setError('It could not be copied.'));
        }}
      >
        {copied ? 'Copied' : 'Copy the message'}
      </Button>
      <ErrorLine className="mt-2">{error}</ErrorLine>
    </div>
  );
}
