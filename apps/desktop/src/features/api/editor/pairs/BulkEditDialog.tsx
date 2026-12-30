import type { ApiRequest } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Textarea } from '@/components/ui/textarea';
import { queryParams } from '../queryParams';
import { headerLines, parseHeaders } from './bulkHeaders';

export function BulkEditDialog({
  kind,
  request,
  onChange,
  close,
}: {
  kind: 'params' | 'headers';
  request: ApiRequest;
  onChange: (request: ApiRequest) => void;
  close: () => void;
}) {
  const params = kind === 'params' ? queryParams(request.url) : undefined;
  const original = params ? params.parts.join('\n') : headerLines(request.headers);
  const [text, setText] = useState(original);
  const [error, setError] = useState('');
  const title = params ? 'Edit query params' : 'Edit request headers';
  return (
    <ActionDialog
      testId="api-bulk-edit"
      title={title}
      size="medium"
      description={
        params
          ? 'Enter one encoded key=value pair per line or paste a query string. Use %23 for a literal #.'
          : 'Enter one Key: Value per line. Start a line with // to disable it.'
      }
      dirty={text !== original}
      onCancel={close}
      error={error}
      submit={{ testId: 'api-bulk-apply', label: 'Apply changes', disabled: text === original }}
      onSubmit={() => {
        if (params) {
          if (text.includes('#')) return setError('Remove the URL fragment or encode # as %23.');
          const query = text.replace(/^\?/, '').replace(/\r?\n$/, '');
          onChange({ ...request, url: params.withParts(query ? query.split(/&|\r?\n/) : []) });
        } else {
          const result = parseHeaders(text, request.headers);
          if (!result.rows) return setError(result.error);
          onChange({ ...request, headers: result.rows });
        }
        close();
      }}
    >
      <Textarea
        aria-label={title}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          setError('');
        }}
        className="min-h-52 font-mono text-sm"
        spellCheck={false}
        autoComplete="off"
      />
    </ActionDialog>
  );
}
