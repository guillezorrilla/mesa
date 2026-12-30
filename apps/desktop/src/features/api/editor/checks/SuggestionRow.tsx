import type { ApiCheck, ApiSuggestion } from '@mesa/core/browser';
import { Pencil } from 'lucide-react';
import { useId, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Badge } from '@/components/ui/badge';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { CheckFields } from './CheckFields';
import { keyOf, kinds, problemOf } from './check';

/** One proposed test: pick it, or change what it expects first. */
export function SuggestionRow({
  suggestion,
  check,
  picked,
  pick,
  change,
}: {
  suggestion: ApiSuggestion;
  /** The test as edited here. */
  check: ApiCheck;
  picked: boolean;
  pick: (on: boolean) => void;
  change: (check: ApiCheck) => void;
}) {
  const note = useId();
  const [editing, edit] = useState(false);
  const { outcome, from } = suggestion;
  const edited = keyOf(check) !== keyOf(suggestion.check);
  const problem = problemOf(check);
  return (
    <li className="grid gap-2 px-3 py-2">
      <div className="flex items-start gap-2">
        <Label className="min-w-0 flex-1 items-start gap-3 font-normal">
          <Checkbox checked={picked} onCheckedChange={(on) => pick(on === true)} />
          <span className="grid min-w-0 flex-1 gap-1 [overflow-wrap:anywhere]">
            <span>{edited ? `${kinds[check.kind]} (edited)` : outcome.label}</span>
            <span className="text-muted-foreground text-xs">
              {edited ? (
                'Not run yet.'
              ) : (
                <>
                  {!outcome.passed && <span className="text-state-failed">Fails now. </span>}
                  Last response: <span className="font-mono">{outcome.actual}</span>
                </>
              )}
            </span>
          </span>
        </Label>
        {from === 'contract' && <Badge variant="outline">Contract</Badge>}
        <IconButton
          icon={Pencil}
          label={`Edit ${outcome.label}`}
          aria-expanded={editing}
          onClick={() => edit(!editing)}
        />
      </div>
      {editing && (
        <div className="flex flex-wrap gap-2 pl-7 *:min-w-32 *:flex-1">
          <CheckFields
            check={check}
            n={`for ${outcome.label}`}
            invalid={!!problem}
            note={note}
            change={change}
          />
        </div>
      )}
      {problem && (
        <ErrorLine id={note} className="pl-7 text-xs">
          {problem}
        </ErrorLine>
      )}
    </li>
  );
}
