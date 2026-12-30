import { ColouredCode } from '@/components/text/markdown/ColouredCode';
import { prettyJson } from '../prettyJson';

export function Preview({ text }: { text: string }) {
  const data: unknown = JSON.parse(text);
  if (!data || typeof data !== 'object') return <pre>{text}</pre>;
  try {
    // A table cannot represent duplicate keys or numbers outside JS precision.
    if (prettyJson(JSON.stringify(data)) !== text) return <pre>{text}</pre>;
    const entries = Object.entries(data);
    return (
      <div>
        {entries.slice(0, 200).map(([key, value]) => (
          <div
            key={key}
            className="grid grid-cols-[30%_minmax(0,1fr)] gap-3 border-b py-2 [overflow-wrap:anywhere]"
          >
            <span className="text-muted-foreground">{key}</span>
            <code>{typeof value === 'string' ? value : JSON.stringify(value)}</code>
          </div>
        ))}
        {entries.length > 200 && (
          <p>Showing the first 200 fields. Use Raw to inspect all fields.</p>
        )}
      </div>
    );
  } catch {
    return <pre>{text}</pre>;
  }
}

export function Frames({ body, media }: { body: string; media: string }) {
  const text = body.replace(/\r\n?/g, '\n');
  const separator = /event-stream/i.test(media)
    ? /\n\n+/
    : /json-seq/i.test(media)
      ? '\u001e'
      : /\n+/;
  const lines = (text.startsWith('\u001e') ? text.slice(1) : text).trimEnd().split(separator, 501);
  return (
    <div className="divide-y">
      {lines.slice(0, 500).map((line, i) => {
        // Preserve SSE metadata and multi-line events intact. Only prettify standalone JSON.
        const data = /event-stream/i.test(media) ? /^data: ?([^\n]*)$/.exec(line)?.[1] : line;
        const json = data && prettyJson(data);
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: Captured records are immutable.
          <div key={i} className="grid grid-cols-[auto_minmax(0,1fr)] items-baseline gap-4 py-2">
            <span className="text-xs text-muted-foreground tabular-nums">Event {i + 1}</span>
            <ColouredCode
              code={json || line}
              language={json ? 'json' : undefined}
              className="whitespace-pre-wrap font-mono text-[13px] leading-[22px] [overflow-wrap:anywhere]"
            />
          </div>
        );
      })}
      {lines.length > 500 && <p>Showing the first 500 records. Choose Raw to see all records.</p>}
    </div>
  );
}
