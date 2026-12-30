import type { ApiBodyDraft, ApiRequest } from '@mesa/core/browser';
import { WandSparkles } from 'lucide-react';
import { useId, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { CodeField } from '@/components/text/CodeField';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Textarea } from '@/components/ui/textarea';
import { PairTable } from '../PairTable';
import { prettyJson, prettyLimit } from '../prettyJson';
import { decodePair, encodePair } from '../queryParams';
import { bodyProblem, draftFor, mediaType, withBody } from './bodyDraft';
import { UploadField } from './UploadField';
import type { Uploads } from './useUploads';

const modes = ['none', 'form-data', 'x-www-form-urlencoded', 'raw', 'binary', 'GraphQL'] as const;

export function BodyPanel({ request, uploads }: { request: ApiRequest; uploads: Uploads }) {
  const id = useId();
  const draft = draftFor(request);
  const { mode, format } = draft;
  const [error, setError] = useState('');
  const update = (patch: Partial<ApiBodyDraft>, file?: File, index?: number) => {
    setError('');
    uploads.change(withBody(request, { ...draft, ...patch }), file, index);
  };
  const raw = draft.raw ?? '';
  function beautify() {
    const result = prettyJson(raw, true);
    if (!result) {
      setError(
        raw.length > prettyLimit
          ? 'Format JSON supports up to 256K characters.'
          : 'Invalid JSON. Check quotes, commas and variable braces.',
      );
    } else if (result !== raw) update({ raw: result });
  }
  const active = request.headers.filter(
    (row) => row.enabled && row.key.trim().toLowerCase() === 'content-type',
  );
  const media = active[0]?.value.split(';')[0]?.trim().toLowerCase();
  const expected = mediaType(draft);
  const mismatch =
    expected &&
    media !== expected &&
    !(expected === 'application/json' && media?.endsWith('+json'));
  return (
    <div className="flex h-full flex-col gap-2">
      <div className="flex min-h-8 shrink-0 flex-wrap items-center gap-2">
        <RadioGroup
          aria-label="Body type"
          className="flex flex-wrap gap-3"
          value={mode}
          onValueChange={(mode) => update({ mode: mode as ApiBodyDraft['mode'] })}
        >
          {modes.map((value) => (
            <label
              htmlFor={id + value}
              key={value}
              className="flex cursor-pointer items-center gap-1 whitespace-nowrap text-muted-foreground hover:text-foreground has-[[aria-checked=true]]:text-foreground"
            >
              <RadioGroupItem
                id={id + value}
                aria-label={value}
                value={value}
                className="size-3.5 aria-checked:border-state-working aria-checked:text-state-working [&_svg]:fill-current"
              />
              {value}
            </label>
          ))}
        </RadioGroup>
        {mode === 'raw' && (
          <div className="flex h-8 flex-1 items-center justify-between gap-2">
            <div className="w-25">
              <NativeSelect
                size="sm"
                aria-label="Raw format"
                className="border-0 px-2 pr-8 text-state-working shadow-none dark:bg-transparent"
                value={format}
                onChange={(e) => update({ format: e.target.value as ApiBodyDraft['format'] })}
              >
                {['JSON', 'Text', 'JavaScript', 'HTML', 'XML'].map((value) => (
                  <option key={value}>{value}</option>
                ))}
              </NativeSelect>
            </div>
            {format === 'JSON' && (
              <Button
                type="button"
                size="sm"
                variant="ghost"
                className="text-state-working"
                disabled={!raw.trim()}
                onClick={beautify}
              >
                <WandSparkles aria-hidden /> Beautify
              </Button>
            )}
          </div>
        )}
      </div>
      {active.length > 1 ? (
        <ErrorLine>Multiple Content-Type headers are enabled. Keep one in Headers.</ErrorLine>
      ) : mode === 'form-data' &&
        active.length > 0 &&
        active[0]?.value.trim().toLowerCase() !== expected ? (
        <ErrorLine>
          Remove the Content-Type override in Headers so Mesa can set the multipart boundary.
        </ErrorLine>
      ) : mismatch && (active.length > 0 || (mode !== 'form-data' && mode !== 'binary')) ? (
        <p className="text-xs text-muted-foreground">
          {active.length
            ? `Content-Type in Headers overrides ${expected}.`
            : 'No Content-Type set.'}
          {!active.length && (
            <Button type="button" variant="ghost" size="xs" onClick={() => update({})}>
              Set {expected}
            </Button>
          )}
        </p>
      ) : null}
      {mode === 'none' && <p className="text-muted-foreground">This request has no body.</p>}
      {mode === 'raw' && (
        <CodeField
          aria-label={format === 'JSON' ? 'JSON body' : 'Raw body'}
          aria-invalid={!!error}
          className="min-h-28 flex-1"
          placeholder={format === 'JSON' ? '{"enabled": true}' : 'Enter the request body'}
          value={raw}
          language={format.toLowerCase()}
          onChange={(event) => update({ raw: event.target.value })}
        />
      )}
      {mode === 'x-www-form-urlencoded' && (
        <div>
          <PairTable
            rows={(draft.form ?? []).map(decodePair)}
            onChange={(rows) => update({ form: rows.map(encodePair) })}
          />
        </div>
      )}
      {mode === 'form-data' && (
        <div>
          <PairTable
            files={uploads.picks}
            rows={draft.multipart ?? []}
            onChange={(multipart, file, index) => update({ multipart }, file, index)}
          />
        </div>
      )}
      {mode === 'binary' && (
        <UploadField
          label="Binary body"
          name={draft.file}
          file={uploads.picks[0]?.file}
          choose={(file) => update({ file: file.name }, file)}
        />
      )}
      {(mode === 'binary' || mode === 'form-data') && (
        <p className="text-xs text-muted-foreground">
          Up to 1 MiB including form fields and boundaries. Only file names are saved.
        </p>
      )}
      {mode === 'GraphQL' && (
        <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,14rem),1fr))] gap-4">
          <label htmlFor={`${id}query`}>
            Query
            <Textarea
              id={`${id}query`}
              aria-label="Query"
              className="mt-2 min-h-28 font-mono"
              value={draft.query ?? ''}
              spellCheck={false}
              placeholder="query { shop { id } }"
              onChange={(e) => update({ query: e.target.value })}
            />
          </label>
          <label htmlFor={`${id}variables`}>
            Variables
            <Textarea
              id={`${id}variables`}
              aria-label="Variables"
              className="mt-2 min-h-28 font-mono"
              value={draft.variables ?? ''}
              spellCheck={false}
              placeholder="{}"
              onChange={(e) => update({ variables: e.target.value })}
            />
          </label>
        </div>
      )}
      <ErrorLine>{error || uploads.problem || bodyProblem(draft)}</ErrorLine>
    </div>
  );
}
