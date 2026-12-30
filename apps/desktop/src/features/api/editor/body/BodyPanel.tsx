import type { ApiRequest } from '@mesa/core/browser';
import { Braces } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { PairTable } from '../PairTable';
import { prettyJson, prettyLimit } from '../prettyJson';
import { queryParams } from '../queryParams';

const types = { JSON: 'application/json', Form: 'application/x-www-form-urlencoded', Raw: '' };

export function BodyPanel({
  request,
  onChange,
}: {
  request: ApiRequest;
  onChange: (request: ApiRequest) => void;
}) {
  const { headers, body } = request;
  const active = headers.filter((h) => h.enabled && h.key.trim().toLowerCase() === 'content-type');
  const media = active[0]?.value.split(';')[0]?.trim().toLowerCase();
  const json = media === types.JSON || media?.endsWith('+json');
  const [mode, choose] = useState<keyof typeof types>(() =>
    media === types.Form ? 'Form' : json || (!media && /^\s*[[{]/.test(body)) ? 'JSON' : 'Raw',
  );
  const [error, setError] = useState('');
  const change = (text: string) => {
    setError('');
    onChange({ ...request, body: text });
  };
  function format() {
    const result = prettyJson(body, true);
    if (!result) {
      setError(
        body.length > prettyLimit
          ? 'Format JSON supports up to 256K characters.'
          : 'Invalid JSON. Check quotes, commas and variable braces.',
      );
    } else if (result !== body) change(result);
  }
  const expected = types[mode];
  const mismatch = expected && (mode === 'JSON' ? !json : media !== expected);
  function setType() {
    const header = { key: 'Content-Type', value: expected, description: '', enabled: true };
    onChange({
      ...request,
      headers: active.length
        ? headers.map((h) => (h === active[0] ? { ...h, value: expected } : h))
        : [...headers, header],
    });
  }
  return (
    <div className="flex h-full flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <SegmentedControl<keyof typeof types>
          label="Body editor"
          options={[
            ['Raw', 'Raw'],
            ['JSON', 'JSON'],
            ['Form', 'URL encoded'],
          ]}
          value={mode}
          onChange={(next) => {
            setError('');
            choose(next);
          }}
        />
        {mode === 'JSON' && (
          <Button
            type="button"
            size="sm"
            variant="ghost"
            className="ml-auto"
            disabled={!body.trim()}
            onClick={format}
          >
            <Braces aria-hidden /> Format JSON
          </Button>
        )}
      </div>
      {active.length > 1 ? (
        <ErrorLine>Multiple Content-Type headers are enabled. Keep one in Headers.</ErrorLine>
      ) : mismatch ? (
        <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
          <span>{active.length ? 'Different Content-Type in Headers' : 'No Content-Type set'}</span>
          <Button type="button" size="xs" variant="outline" onClick={setType}>
            Set {expected}
          </Button>
        </div>
      ) : null}
      {mode === 'Form' ? (
        <FormFields body={body} change={change} />
      ) : (
        <Textarea
          aria-label={mode === 'JSON' ? 'JSON body' : 'Raw body'}
          aria-invalid={!!error}
          className="min-h-24 flex-1 resize-none font-mono leading-relaxed md:text-[13px]"
          placeholder={mode === 'JSON' ? '{"enabled": true}' : 'Enter the request body'}
          value={body}
          spellCheck={false}
          onChange={(event) => change(event.target.value)}
        />
      )}
      <ErrorLine>{error}</ErrorLine>
    </div>
  );
}

function FormFields({ body, change }: { body: string; change: (text: string) => void }) {
  if (/[#\r\n]/.test(body) || body.split('&', 501).length > 500)
    return (
      <ErrorLine>
        Use Raw for more than 500 fields, line breaks or unescaped # characters.
      </ErrorLine>
    );
  const params = queryParams(`?${body}`);
  return (
    <div>
      <PairTable
        query
        rows={params.rows}
        onChange={(next) => change(params.replace(next).slice(1))}
      />
    </div>
  );
}
