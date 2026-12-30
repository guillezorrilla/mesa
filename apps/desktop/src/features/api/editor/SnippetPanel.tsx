import type { ApiAuthorization, ApiRequest } from '@mesa/core/browser';
import { CodeXml, Copy, Download, LockKeyhole, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { ColouredCode } from '@/components/text/markdown/ColouredCode';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { useCopyText } from '@/lib/calls/useCopyText';
import { useSnippet } from './useSnippet';

const formats = {
  curl: ['cURL', 'sh', 'bash'],
  fetch: ['JavaScript / Fetch', 'js', 'javascript'],
  python: ['Python / Requests', 'py', 'python'],
  swift: ['Swift / URLSession', 'swift', 'swift'],
  http: ['HTTP', 'http', 'http'],
} as const;

export function SnippetPanel({
  request,
  authorization,
  close,
}: {
  request: ApiRequest;
  authorization?: ApiAuthorization;
  close: () => void;
}) {
  const [language, pick] = useState<keyof typeof formats>('curl');
  const [name, extension, syntax] = formats[language];
  const result = useSnippet(request, language, authorization);
  const snippet = result?.snippet;
  const copy = useCopyText();
  const languageField = useRef<HTMLSelectElement>(null);
  useEffect(() => {
    languageField.current?.focus();
  }, []);
  return (
    <aside
      aria-label="Code snippet"
      className="flex min-h-0 w-full min-w-0 flex-col border-t bg-background text-[13px] @max-[50rem]:h-[48%] @[50rem]:w-[38%] @[50rem]:min-w-80 @[50rem]:max-w-xl @[50rem]:border-t-0 @[50rem]:border-l"
      onKeyDown={(event) => {
        if (event.key === 'Escape' && !event.defaultPrevented) close();
      }}
    >
      <div className="flex min-h-11 items-center gap-2 border-b pr-2 pl-4 font-semibold text-sm">
        <CodeXml aria-hidden className="size-4" /> Code snippet{' '}
        <IconButton className="ml-auto" label="Close code" icon={X} onClick={close} />
      </div>
      <div className="flex items-center gap-2 px-3 py-2 [&_[data-slot=native-select-wrapper]]:min-w-0">
        <NativeSelect
          ref={languageField}
          size="sm"
          aria-label="Language"
          value={language}
          onChange={(e) => pick(e.target.value as keyof typeof formats)}
        >
          {Object.entries(formats).map(([value, [label]]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </NativeSelect>
        {snippet && (
          <>
            <Button asChild size="icon-sm" variant="ghost">
              <a
                href={`data:text/plain;charset=utf-8,${encodeURIComponent(snippet)}`}
                download={`request.${extension}`}
                aria-label="Download snippet"
                title="Download snippet"
              >
                <Download aria-hidden />
              </a>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => void copy(snippet, `${name} snippet`)}
            >
              <Copy aria-hidden />
              Copy
            </Button>
          </>
        )}
      </div>
      {!result && <Working>Preparing snippet...</Working>}
      <ErrorLine className="px-4">{result?.error}</ErrorLine>
      {snippet && (
        <div className="flex min-h-0 flex-1 select-text overflow-auto py-2 font-mono leading-6">
          <pre aria-hidden className="select-none px-3 text-right text-muted-foreground">
            {snippet
              .split('\n')
              .map((_, i) => i + 1)
              .join('\n')}
          </pre>
          <ColouredCode
            language={syntax}
            code={snippet}
            aria-label="Snippet preview"
            tabIndex={0}
            className="flex-1 pr-3 outline-none focus-visible:ring-2 focus-visible:ring-inset"
          />
        </div>
      )}
      <footer className="mt-auto max-h-[40%] space-y-1 overflow-auto border-t bg-panel p-4 text-xs text-muted-foreground leading-relaxed">
        {result?.notes?.map((note) => (
          <p key={note}>{note}</p>
        ))}
        <p>
          <LockKeyhole aria-hidden className="mr-1 inline size-4" />
          Private values use placeholders. Review the host and path before sharing.
        </p>
      </footer>
    </aside>
  );
}
