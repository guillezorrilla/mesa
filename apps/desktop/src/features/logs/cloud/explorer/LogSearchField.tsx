import { CLOUD_SEVERITIES } from '@mesa/core/browser';
import { Search, Sparkles } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import type { CloudFilters } from '@/lib/client/projects/logs';
import { useResetState } from '@/lib/useResetState';
import { useLogAgent } from '../useLogAgent';
import { useSlashFocus } from './useSlashFocus';

const question =
  /^(what|which|why|when|who|how|did|is|are|can|show me|find all|explain|summari[sz]e|compare|list all)\s|\?$/i;

/** Only a new draft can become a question. Replaying a literal search never asks Claude. */
export function LogSearchField(props: {
  filters: CloudFilters;
  editor: boolean;
  selected: number;
  onClear: () => void;
  busy: boolean;
  onSearch: (filters: CloudFilters) => void;
  onAsk: (question: string) => Promise<boolean>;
}) {
  const { name } = useLogAgent();
  const { filters } = props;
  const [mode, setMode] = useState('auto');
  const [text, setText] = useResetState(filters.text ?? '', filters.text);
  const box = useSlashFocus<HTMLInputElement>(!props.editor);
  const value = text.trim();
  const ask = mode === 'ask' || (mode === 'auto' && value !== filters.text && question.test(value));
  return (
    <>
      <form
        aria-label="Search logs"
        className="flex min-w-0 items-center gap-2 [&_[data-slot=native-select-wrapper]]:w-auto"
        action={async () => {
          if (ask) {
            if (value && !props.busy) await props.onAsk(value);
          } else props.onSearch({ ...filters, text: value || undefined });
        }}
      >
        <Input
          ref={box}
          type="search"
          aria-label="Search or ask about logs"
          aria-describedby="log-search-action"
          placeholder="Search by request ID, customer or message, or ask a question"
          value={text}
          onChange={(event) => setText(event.currentTarget.value)}
          className="min-w-0 flex-1"
        />
        <NativeSelect
          aria-label="Search mode"
          value={mode}
          onChange={(event) => setMode(event.currentTarget.value)}
        >
          <NativeSelectOption value="auto">Auto</NativeSelectOption>
          <NativeSelectOption value="search">Search only</NativeSelectOption>
          <NativeSelectOption value="ask">Ask {name}</NativeSelectOption>
        </NativeSelect>
        <NativeSelect
          aria-label="Minimum severity"
          title="Include this severity and higher"
          value={filters.severity ?? ''}
          onChange={(event) => {
            const severity = CLOUD_SEVERITIES.find((level) => level === event.currentTarget.value);
            props.onSearch({ ...filters, severity });
          }}
        >
          <NativeSelectOption value="">Any severity</NativeSelectOption>
          {CLOUD_SEVERITIES.map((level) => (
            <NativeSelectOption key={level} value={level}>
              {level.toUpperCase()}+
            </NativeSelectOption>
          ))}
        </NativeSelect>
        <Button type="submit" disabled={ask && (!value || props.busy)} className="min-w-32">
          {ask ? <Sparkles aria-hidden /> : <Search aria-hidden />}
          <span id="log-search-action" aria-live="polite">
            {ask ? `Ask ${name}` : 'Search'}
          </span>
        </Button>
      </form>
      {ask && (
        <p className="-my-1 text-xs text-muted-foreground" role="status">
          {name} reads recent logs matching your filters and gets the IDs of selected entries.
          Choose Search only to find these words instead.
        </p>
      )}
      {props.selected > 0 && (
        <div className="-my-1 flex items-center gap-2 text-xs">
          <span role="status">{props.selected} selected</span>
          <Button
            type="button"
            size="xs"
            variant="outline"
            onClick={() => {
              setText(props.selected === 1 ? 'Explain this entry' : 'Explain these entries');
              setMode('ask');
              box.current?.focus();
            }}
          >
            Explain selection
          </Button>
          <Button type="button" size="xs" variant="ghost" onClick={props.onClear}>
            Clear selection
          </Button>
        </div>
      )}
    </>
  );
}
