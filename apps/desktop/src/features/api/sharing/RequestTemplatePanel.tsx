import type { SharedRequestTemplate } from '@mesa/core';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { methodColor } from '../editor/methodColor';

/** Both people see the same sanitized template, never the local draft. */
export function RequestTemplatePanel({ template }: { template: SharedRequestTemplate }) {
  const { method, url, header, body } = template.item[0].request;
  return (
    <div className="grid min-w-0 gap-2 rounded-md border bg-muted/40 p-3 text-xs">
      <div className="flex items-baseline gap-2 font-mono">
        <strong className={methodColor(method)}>{method}</strong>
        <span className="break-all">{url}</span>
      </div>
      {!!header?.length && (
        <p className="break-words">Disabled headers: {header.map((h) => h.key).join(', ')}</p>
      )}
      {body && (
        <p>
          Body placeholder <code>{body.raw}</code>
        </p>
      )}
      <FoldGroup name="Template JSON" folded>
        <pre className="mt-2 max-h-48 overflow-auto whitespace-pre-wrap break-all leading-5">
          {JSON.stringify(template, null, 2)}
        </pre>
      </FoldGroup>
    </div>
  );
}
