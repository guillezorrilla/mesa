import type { ApiPair } from '@mesa/core/browser';
import { Input } from '@/components/ui/input';
import { effectiveVariables, needsValue, type VariableScope } from './variables/scope';
import { tokenLook } from './variables/VariableInput';
import { VariableMenu } from './variables/VariableMenu';

export function UrlField({
  url,
  variables,
  scope,
  onChange,
}: {
  url: string;
  variables: ApiPair[];
  scope?: VariableScope;
  onChange: (value: string) => void;
}) {
  const known = effectiveVariables(variables);
  const parts = url.split(/(\{\{[^{}]+\}\})/);
  const tokens = [
    ...new Set(
      parts
        .filter((_, i) => i % 2)
        .map((part) => part.slice(2, -2).trim())
        .filter(Boolean),
    ),
  ];
  const inspect = scope && tokens.length > 0;
  return (
    <div className="@container/url relative min-w-0 flex-1 border-l">
      <Input
        data-request-url=""
        role="combobox"
        aria-label="Request URL"
        aria-autocomplete="list"
        aria-expanded={false}
        autoComplete="off"
        spellCheck={false}
        placeholder="Enter URL or type {{ for variables"
        className={`peer h-9 rounded-none border-0 font-mono shadow-none focus-visible:ring-inset dark:bg-transparent ${inspect ? 'pr-10' : ''}`}
        value={url}
        onChange={(e) => onChange(e.target.value)}
      />
      {parts.length > 1 && (
        <div
          className={`pointer-events-none absolute inset-0 truncate bg-background px-3 font-mono text-sm leading-9 whitespace-pre peer-focus:hidden @max-[11rem]/url:hidden ${inspect ? 'pr-10' : ''}`}
        >
          {parts.map((part, i) => {
            const name = i % 2 ? part.slice(2, -2).trim() : '';
            const color = tokenLook(!needsValue(known.get(name)?.row.value));
            return (
              // biome-ignore lint/suspicious/noArrayIndexKey: Identical adjacent tokens need distinct anchors.
              <span key={`${i}-${part}`}>
                {scope && name ? (
                  <VariableMenu scope={scope} token={part} names={tokens} className={color} />
                ) : (
                  <span aria-hidden className={name ? color : undefined}>
                    {part}
                  </span>
                )}
              </span>
            );
          })}
        </div>
      )}
      {inspect && <VariableMenu scope={scope} names={tokens} />}
    </div>
  );
}
