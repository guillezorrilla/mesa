import type { ApiPair, ApiRequest } from '@mesa/core/browser';
import { Copy } from 'lucide-react';
import { useEffect, useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Working } from '@/components/status/Working';
import { ColouredCode } from '@/components/text/markdown/ColouredCode';
import { useCall } from '@/lib/calls/useCommand';
import { useCopyText } from '@/lib/calls/useCopyText';

// Use a one-off call so the shared read cache never holds a raw request as its key.
function useSnippet(request: ApiRequest) {
  const call = useCall();
  const [result, setResult] = useState<{ snippet: string } | { error: string }>();
  useEffect(() => {
    let current = true;
    const input = { ...request, body: request.body ? '{{body}}' : '' };
    void call('api.snippet', { request: input, variables: [] }).then((reply) => {
      if (current) setResult(reply.ok ? reply.data : { error: reply.error.message });
    });
    return () => {
      current = false;
    };
  }, [call, request]);
  return result;
}

export function SnippetDialog({
  request,
  close,
}: {
  request: ApiRequest;
  variables: ApiPair[];
  close: () => void;
}) {
  const result = useSnippet(request);
  const snippet = result && 'snippet' in result ? result.snippet : undefined;
  const copy = useCopyText();
  return (
    <ActionDialog
      title="Copy as cURL"
      testId="api-snippet"
      size="large"
      description="Review the host and path before sharing. Replace placeholders for variables, private values and the body before running."
      note="POSIX shell. TLS verification stays on and redirects stay off."
      cancel="Close"
      onCancel={close}
      error={result && 'error' in result ? result.error : undefined}
      submit={{
        testId: 'api-snippet-copy',
        label: (
          <>
            <Copy aria-hidden />
            Copy cURL
          </>
        ),
        disabled: !snippet,
      }}
      onSubmit={() => {
        if (snippet) void copy(snippet, 'cURL command');
      }}
    >
      {!result && <Working>Preparing command...</Working>}
      {snippet && (
        <ColouredCode
          language="bash"
          code={snippet}
          className="select-text whitespace-pre-wrap break-words rounded-lg border bg-panel p-4 font-mono text-[13px] leading-6 [overflow-wrap:anywhere]"
        />
      )}
    </ActionDialog>
  );
}
