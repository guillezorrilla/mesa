import type { ViewQuery } from '@mesa/core';
import { useState } from 'react';
import { CHOICE_CARD } from '@/components/controls/ChoiceCards';
import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { cn } from '@/lib/utils';
import type { FollowDialogProps } from '../../tracker/trackers';
import { FollowDialogFrame } from '../FollowDialogFrame';
import { useFollowView } from '../useFollowView';
import { type Pick, ViewPicker } from './ViewPicker';

type Kind = 'current' | 'next' | 'filter' | 'epic' | 'jql';
const KINDS: readonly [Kind, string, string][] = [
  ['current', 'Current sprint', "A board's active sprint"],
  ['next', 'Next sprint', "What's planned next"],
  ['filter', 'Saved filter', 'A filter you keep in Jira'],
  ['epic', 'Epic', 'An epic and its child tickets'],
  ['jql', 'JQL query', 'Anything else'],
];

/**
 * A new Jira view, picked by what it reads, with Only mine and Hide done, a live count of its
 * tickets, and the JQL Mesa sends under Advanced. It takes the name typed, else one after what it
 * reads.
 */
export function FollowViewDialog(props: FollowDialogProps) {
  const [kind, setKind] = useState<Kind>('current');
  const [picked, setPicked] = useState<Pick>();
  const [jql, setJql] = useState('');
  const [typedName, setTypedName] = useState('');
  const [checkedJql, setCheckedJql] = useState('');
  const [key, setKey] = useState('');
  const epic = key.trim().toUpperCase();
  const filter = kind === 'filter';
  const query: ViewQuery | undefined =
    kind === 'epic'
      ? /^[A-Z][A-Z0-9_]*-[1-9]\d*$/.test(epic)
        ? { jql: `(key = ${epic} OR parent = ${epic})` }
        : undefined
      : kind === 'jql'
        ? checkedJql.trim()
          ? { jql: checkedJql.trim() }
          : undefined
        : picked && (filter ? { filter: picked.id } : { board: Number(picked.id), sprint: kind });
  const base =
    kind === 'epic'
      ? `Epic ${epic}`
      : kind === 'jql'
        ? 'JQL view'
        : filter
          ? (picked?.name ?? 'Saved filter')
          : `${picked?.name ?? 'Board'} ${kind === 'next' ? 'next sprint' : 'sprint'}`;
  const { views, view, name, suggested, acting, follow, toggles } = useFollowView(
    props.onFollowed,
    query,
    base,
    typedName,
  );
  // A typed name another view has is refused before it is saved, not after.
  const taken = (views ?? []).find((v) => v.name.toLowerCase() === name.toLowerCase())?.name;
  return (
    <FollowDialogFrame
      tracker="jira"
      view={view}
      name={name}
      words={{ query: 'the JQL Mesa sends' }}
      waiting={
        kind === 'epic'
          ? 'Enter an epic key, such as APP-142.'
          : kind === 'jql'
            ? 'Type a query, then click outside it to count its tickets.'
            : 'Pick a board or filter.'
      }
      labels={{ mine: 'Only my tickets', hideDone: 'Hide done tickets' }}
      {...toggles}
      disabled={acting || !view || taken !== undefined}
      onSubmit={follow}
      onCancel={props.onCancel}
    >
      <fieldset className="grid grid-cols-2 gap-2">
        <legend className="sr-only">What to follow</legend>
        {KINDS.map(([value, label, hint]) => (
          <button
            key={value}
            type="button"
            aria-pressed={kind === value}
            onClick={() => {
              // Boards and saved filters are different lists: switching picks again.
              if ((value === 'filter') !== filter) setPicked(undefined);
              setKind(value);
            }}
            className={cn(
              CHOICE_CARD,
              'grid gap-0.5 py-3 text-left aria-[pressed=false]:hover:bg-accent',
            )}
          >
            <span className="text-sm font-medium">{label}</span>
            <span className="text-xs text-muted-foreground">{hint}</span>
          </button>
        ))}
      </fieldset>
      {kind === 'epic' ? (
        <Input
          aria-label="Epic key"
          placeholder="Epic key, e.g. APP-142"
          value={key}
          onChange={(event) => setKey(event.target.value)}
        />
      ) : kind === 'jql' ? (
        <Textarea
          aria-label="JQL"
          placeholder="project = HB AND labels = backend"
          value={jql}
          onChange={(event) => setJql(event.currentTarget.value)}
          onBlur={() => setCheckedJql(jql)}
        />
      ) : (
        <ViewPicker kind={filter ? 'filter' : 'board'} picked={picked} onPick={setPicked} />
      )}
      <div className="grid gap-1.5">
        <Label htmlFor="view-name">
          Name <span className="font-normal text-muted-foreground">(optional)</span>
        </Label>
        <Input
          id="view-name"
          placeholder={suggested}
          value={typedName}
          aria-invalid={taken !== undefined || undefined}
          aria-describedby={taken === undefined ? undefined : 'view-name-taken'}
          onChange={(event) => setTypedName(event.currentTarget.value)}
        />
        {taken !== undefined && (
          <Muted id="view-name-taken" size="xs" className="text-destructive">
            You already have a view named {taken}. Pick another name.
          </Muted>
        )}
      </div>
    </FollowDialogFrame>
  );
}
