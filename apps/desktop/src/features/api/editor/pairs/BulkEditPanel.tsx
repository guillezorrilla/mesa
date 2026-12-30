import type { ApiRequest } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { parseParams, queryParams, withParams } from '../queryParams';
import { headerLines, parseHeaders } from './bulkHeaders';

export function BulkEditPanel({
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
  const params = kind === 'params' ? queryParams(request) : undefined;
  const current = params
    ? params.map((row) => (row.enabled ? '' : '#') + row.part).join('\n')
    : headerLines(request.headers);
  const [original] = useState(current);
  const [text, setText] = useState(original);
  const [error, setError] = useState('');
  const input = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    input.current?.focus();
  }, []);
  const stale = original !== current;
  function apply() {
    if (stale) return;
    if (params) {
      const query = text.startsWith('?') && !original.startsWith('?') ? text.slice(1) : text;
      const lines = query ? query.split(/&|\r?\n/) : [];
      if (lines.some((line) => line.slice(1).includes('#')))
        return setError('Remove the URL fragment or encode # as %23.');
      onChange(withParams(request, parseParams(lines, params)));
    } else {
      const result = parseHeaders(text, request.headers);
      if (!result.rows) return setError(result.error);
      onChange({ ...request, headers: result.rows });
    }
    close();
  }
  return (
    <>
      <div className="mb-2 flex items-center gap-1">
        <h3 className="mr-auto font-medium">{params ? 'Query params' : 'Headers'}</h3>
        <Button type="button" variant="ghost" size="sm" onClick={close}>
          Cancel
        </Button>
        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={apply}
          disabled={stale || text === original}
        >
          Apply
        </Button>
      </div>
      <Textarea
        ref={input}
        aria-label={params ? 'Edit query params' : 'Edit request headers'}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          setError('');
        }}
        className="min-h-28 bg-background font-mono text-sm"
        spellCheck={false}
        autoComplete="off"
      />
      <p className="mt-2 text-xs text-muted-foreground">
        {params
          ? 'One encoded key=value per line. Prefix disabled rows with #. Encode a literal # as %23.'
          : 'One Key: Value per line. Prefix disabled rows with //.'}
      </p>
      <ErrorLine>
        {stale ? 'These fields changed. Copy your edits and reopen Bulk Edit.' : error}
      </ErrorLine>
    </>
  );
}
