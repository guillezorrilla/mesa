import { answerParts } from '@mesa/core/browser';
import { Copy, Play } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useCloudCopy } from '../entries/useCloudCopy';
import { AskText } from './AskText';

/**
 * An answer from the cloud-logs agent: its text with each cited entry a button that shows it, and a
 * query it suggests with Apply query and Copy query.
 */
export function AskAnswerPanel(props: {
  answer: string;
  cited: readonly string[];
  onCite?: (id: string) => void;
  onApply?: (query: string) => void;
}) {
  const { text, query } = answerParts(props.answer);
  const { copyText } = useCloudCopy();
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-2">
      <AskText text={text} cited={props.cited} onCite={props.onCite} />
      {query && (
        <div className="grid gap-1.5 rounded-md border bg-muted/30 p-2">
          <code className="font-mono text-[11px] [overflow-wrap:anywhere]">{query}</code>
          <span className="flex gap-1">
            {props.onApply && (
              <Button
                size="sm"
                variant="outline"
                className="h-7"
                onClick={() => props.onApply?.(query)}
              >
                <Play aria-hidden /> Apply query
              </Button>
            )}
            <Button
              size="sm"
              variant="ghost"
              className="h-7"
              onClick={() => copyText(query, 'query')}
            >
              <Copy aria-hidden /> Copy query
            </Button>
          </span>
        </div>
      )}
    </div>
  );
}
