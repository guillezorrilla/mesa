import type { ApiHandoffChange } from '@mesa/core/browser';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';

function describe({ kind, side, subject, fields = [], acceptable }: ApiHandoffChange) {
  const changed = fields.join(', ');
  switch (kind) {
    case 'added':
      if (side === 'local') return 'Removed here, unchanged in the handoff';
      return side === 'both' ? 'Removed here, edited in the handoff' : `Adds this ${subject}`;
    case 'removed':
      if (!acceptable) return 'Added here, kept';
      if (subject === 'headers')
        return 'Not in the handoff. They may only be turned off there. Accept to remove them here';
      if (side === 'both') return 'Removed in the handoff, edited here';
      return side ? 'Removed in the handoff' : 'Not in the handoff. Accept to remove it here';
    case 'edited':
      return acceptable ? `Changes ${changed}` : `Edited only here, kept: ${changed}`;
    case 'ambiguous':
      return 'Name used more than once. Accept to add a separate copy';
    case 'unsupported':
      return 'Uses a protocol client or script here, kept';
  }
}

function Side({ name, text }: { name: string; text?: string }) {
  if (!text) return;
  return (
    <span className="grid grid-cols-[4rem_minmax(0,1fr)] font-normal text-muted-foreground">
      <span>{name}</span>
      <span className="whitespace-pre-line font-mono">{text}</span>
    </span>
  );
}

function Change({ change }: { change: ApiHandoffChange }) {
  return (
    <span className="grid min-w-0 flex-1 gap-1 [overflow-wrap:anywhere]">
      <span className="flex flex-wrap items-center gap-2 text-sm">
        {change.name || 'Untitled'}
        {change.subject === 'headers' && ' headers'}
        {change.side === 'both' && <Badge variant="outline">Conflict</Badge>}
      </span>
      <span className="font-normal">{describe(change)}</span>
      <Side name="Here" text={change.local} />
      <Side name="Handoff" text={change.incoming} />
    </span>
  );
}

// A bulk action never settles a conflict, adds a second copy, or removes headers or work of unknown origin.
function clear({ acceptable, kind, side, subject }: ApiHandoffChange) {
  return (
    acceptable &&
    side !== 'both' &&
    kind !== 'ambiguous' &&
    subject !== 'headers' &&
    (kind !== 'removed' || !!side)
  );
}

/** Both sides of each difference. Nothing is taken from the handoff until it is checked. */
export function HandoffChanges({
  name,
  changes,
  accepted,
  accept,
}: {
  name: string;
  changes: ApiHandoffChange[];
  accepted: string[];
  accept: (ids: string[]) => void;
}) {
  if (!changes.length)
    return <p className="text-xs">No differences to merge. Masked values are not compared.</p>;
  const open = changes.filter((c) => c.acceptable).map((c) => c.id);
  const bulk = changes.filter(clear).map((c) => c.id);
  const all = bulk.every((id) => accepted.includes(id));
  return (
    <fieldset className="grid min-w-0 gap-2 text-xs">
      <legend className="sr-only">Changes to {name}</legend>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p aria-live="polite" className="tabular-nums">
          {accepted.length} of {open.length} accepted
        </p>
        {open.length > 1 && bulk.length > 0 && (
          <Button
            type="button"
            size="sm"
            variant="ghost"
            onClick={() => accept(all ? [] : Array.from(new Set([...accepted, ...bulk])))}
          >
            {all ? 'Clear all' : bulk.length < open.length ? 'Accept clear changes' : 'Accept all'}
          </Button>
        )}
      </div>
      {bulk.length < open.length && (
        <p>
          Check conflicts, repeated names, missing headers and removals without a starting revision
          one at a time.
        </p>
      )}
      <p className="text-muted-foreground">
        Accepted edits keep your host and credentials. A replaced query or body arrives as a
        template to fill in, and new headers arrive disabled. Undo import restores this collection.
      </p>
      <ul className="max-h-72 divide-y overflow-auto rounded-md border">
        {changes.map((change) => (
          <li key={change.id} className="p-3">
            {change.acceptable ? (
              <Label className="items-start text-xs leading-snug">
                <Checkbox
                  checked={accepted.includes(change.id)}
                  onCheckedChange={(checked) =>
                    accept(
                      checked === true
                        ? [...accepted, change.id]
                        : accepted.filter((id) => id !== change.id),
                    )
                  }
                />
                <Change change={change} />
              </Label>
            ) : (
              <div className="pl-6">
                <Change change={change} />
              </div>
            )}
          </li>
        ))}
      </ul>
    </fieldset>
  );
}
