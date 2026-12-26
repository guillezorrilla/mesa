import { Check, Copy } from 'lucide-react';
import { useCopied } from '@/lib/bridge/useCopied';
import { cn } from '@/lib/utils';
import { ErrorLine } from '../status/ErrorLine';
import { CutStartText } from '../text/CutStartText';
import { Button } from '../ui/button';

/**
 * A value to paste elsewhere (a path, a command, a snippet) with Copy, on the app's pasteboard
 * (WKWebView refuses navigator.clipboard). `onCopied` runs on Copy and on a copy of the selected
 * text alike. A one-line value is cut at its start, so a path's file name shows.
 */
export function CopyField(props: {
  value?: string;
  testId?: string;
  multiline?: boolean;
  onCopied?: () => void;
}) {
  const { copied, failed, copy } = useCopied();
  const { value } = props;
  return (
    <div className="grid min-w-0 gap-1">
      <div className="flex min-w-0 items-start gap-1 rounded-md border bg-muted/40 py-1 pr-1 pl-2.5">
        {props.multiline ? (
          <pre
            data-testid={props.testId}
            onCopy={props.onCopied}
            // Wrapped, so a long line shows whole rather than cut at the right.
            className="min-w-0 flex-1 whitespace-pre-wrap break-all py-1 font-mono text-xs"
          >
            {value ?? '...'}
          </pre>
        ) : (
          <CutStartText
            text={value}
            testId={props.testId}
            onCopy={props.onCopied}
            className="self-center"
          />
        )}
        <Button
          type="button"
          size="sm"
          variant="ghost"
          className={cn('min-w-22 justify-start', props.multiline && 'mt-0.5')}
          disabled={!value}
          onClick={() => {
            if (!value) return;
            props.onCopied?.();
            copy(value);
          }}
        >
          {copied ? <Check aria-hidden /> : <Copy aria-hidden />}
          {copied ? 'Copied' : 'Copy'}
        </Button>
        <span role="status" className="sr-only">
          {copied && 'Copied'}
        </span>
      </div>
      <ErrorLine className="text-xs">
        {failed && 'It could not be copied. Select the text and copy it.'}
      </ErrorLine>
    </div>
  );
}
