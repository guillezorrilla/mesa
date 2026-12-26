import { ErrorLine } from '@/components/status/ErrorLine';

/** Mermaid text that could not be drawn, and why, with the line it stopped at. */
export function DiagramError(props: { text: string; error: string }) {
  return (
    <div data-testid="diagram-error" className="space-y-2">
      <ErrorLine className="text-xs">This diagram could not be drawn.</ErrorLine>
      <pre className="whitespace-pre-wrap font-mono text-state-failed text-xs">{props.error}</pre>
      <pre className="overflow-auto rounded-md bg-muted p-3 font-mono text-xs">{props.text}</pre>
    </div>
  );
}
