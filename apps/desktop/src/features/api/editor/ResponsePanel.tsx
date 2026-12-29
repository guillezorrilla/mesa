import { type ApiResponse, formatBytes } from '@mesa/core/browser';
import { CircleAlert, CircleCheck, Copy, SendHorizontal } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { TabLine } from '@/components/controls/TabLine';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { ColouredCode } from '@/components/text/markdown/ColouredCode';
import { useCopyText } from '@/lib/calls/useCopyText';
import { cn } from '@/lib/utils';

// Format only whitespace. Parsing numbers into JS values would round large identifiers.
function prettyJson(text: string) {
  // shortcut: show large responses raw until formatting can run off the UI thread.
  if (!text || text.length > 256 * 1024) return;
  try {
    JSON.parse(text);
  } catch {
    return;
  }
  let depth = 0;
  return text.replace(/"(?:[^"\\]|\\.)*"|\s+|\{\s*\}|\[\s*\]|[{}[\],:]/g, (token) => {
    if (token.startsWith('"')) return token;
    if (!token.trim()) return '';
    if (token.length > 1) return token.trim().replace(/\s/g, '');
    if (token === ':') return ': ';
    if (token === ']' || token === '}') {
      depth--;
      return `\n${'  '.repeat(Math.min(depth, 32))}${token}`;
    }
    if (token !== ',') depth++;
    return `${token}\n${'  '.repeat(Math.min(depth, 32))}`;
  });
}

export function ResponsePanel({
  busy,
  error,
  response,
  onRetry,
  showTests,
}: {
  busy: boolean;
  error?: string;
  response?: ApiResponse;
  onRetry: () => void;
  showTests: () => void;
}) {
  const [tab, setTab] = useState('Body');
  const [mode, setMode] = useState('Pretty');
  const copy = useCopyText();
  const result = busy || error ? undefined : response;
  const pretty = result && prettyJson(result.body);
  const headers = tab === 'Headers';
  const body = mode === 'Pretty' && pretty ? pretty : result?.body;
  const failed = result && result.status >= 400;
  const Status = failed ? CircleAlert : CircleCheck;
  return (
    <section aria-label="Response" className="flex min-h-48 flex-[1.1] flex-col border-t">
      <div
        className="flex flex-wrap items-center gap-3 px-5 pt-3 pb-1 text-xs text-muted-foreground tabular-nums"
        aria-live="polite"
      >
        <h3 className="text-sm font-semibold text-foreground">Response</h3>
        {result && (
          <>
            <span
              className={cn(
                'inline-flex items-center gap-1 rounded-md bg-current/10 px-2 py-1 font-medium',
                failed
                  ? 'text-state-failed'
                  : result.status >= 300
                    ? 'text-state-waiting'
                    : 'text-state-idle',
              )}
            >
              <Status aria-hidden className="size-3.5" /> HTTP {result.status}
            </span>
            <span>{result.elapsedMs} ms</span>
            <span>{formatBytes(result.bytes)}</span>
            {result.outcomes?.length ? (
              <button
                type="button"
                onClick={showTests}
                className={cn(
                  'underline underline-offset-4 focus-visible:ring-2',
                  result.outcomes.some((t) => !t.passed) ? 'text-state-failed' : 'text-state-idle',
                )}
              >
                {result.outcomes.filter((t) => t.passed).length}/{result.outcomes.length} tests
                passed
              </button>
            ) : null}
          </>
        )}
      </div>
      {result && (
        <div className="flex flex-wrap items-center gap-2 border-b px-5 py-1">
          <TabLine
            label="Response"
            look="pill"
            className="mr-auto [&_button]:text-[13px]"
            value={tab}
            onChange={setTab}
            tabs={[
              ['Body', 'Body'],
              ['Headers', `Headers ${result.headers.length}`],
            ]}
          />
          {!headers && pretty && (
            <SegmentedControl
              label="Response format"
              value={mode}
              onChange={setMode}
              options={[
                ['Pretty', 'Pretty'],
                ['Raw', 'Raw'],
              ]}
            />
          )}
          <IconButton
            label={headers ? 'Copy response headers' : 'Copy response'}
            icon={Copy}
            disabled={headers ? !result.headers.length : !body}
            onClick={() =>
              void copy(
                headers
                  ? result.headers.map((h) => `${h.key}: ${h.value}`).join('\n')
                  : (body ?? ''),
                headers ? 'response headers' : 'response',
              )
            }
          />
        </div>
      )}
      <div className="min-h-0 flex-1 select-text overflow-auto px-5 py-2">
        {busy ? (
          <WorkingState>Sending request...</WorkingState>
        ) : error ? (
          <RetryState title="Request failed" message={error} onRetry={onRetry} />
        ) : !result ? (
          <CenteredState icon={SendHorizontal} message="Send a request to see the response." />
        ) : headers ? (
          result.headers.length ? (
            <dl className="divide-y text-[13px] [overflow-wrap:anywhere]">
              {result.headers.map(({ key, value }, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: HTTP permits repeated response headers.
                <div key={i} className="grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)] gap-3 py-2">
                  <dt className="text-muted-foreground">{key}</dt>
                  <dd className="font-mono">{value}</dd>
                </div>
              ))}
            </dl>
          ) : (
            <CenteredState message="No response headers." />
          )
        ) : body ? (
          <ColouredCode
            language={pretty ? 'json' : undefined}
            className="font-mono text-[13px] leading-[22px] whitespace-pre-wrap [overflow-wrap:anywhere]"
            code={body}
          />
        ) : (
          <CenteredState message="No response body." />
        )}
      </div>
    </section>
  );
}
