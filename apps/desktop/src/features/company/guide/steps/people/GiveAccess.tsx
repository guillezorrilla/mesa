import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { GuideField } from '../../GuideField';
import { GuideRow } from '../../GuideRow';
import { Middle } from '../../Middle';
import { useGiveAccess } from './useGiveAccess';

/** Lets people into the library at GitHub: by name, by team, or by a work email GitHub invites. */
export function GiveAccess() {
  const of = useGiveAccess();
  const { access, asks, acting } = of;
  const organization = access.data?.organization;
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-3">
      <div className="flex items-start gap-2">
        <div className="min-w-0 flex-1">
          <GuideField
            field="who"
            label={organization ? 'Name, team or work email' : 'GitHub name'}
            value={of.typed}
            onValue={of.type}
            onKeyDown={(event) => {
              if (event.key !== 'Enter') return;
              // Enter adds them; it does not finish the guide.
              event.preventDefault();
              of.add();
            }}
            wrong={of.error ? { field: 'who', message: of.error } : undefined}
            hint={
              organization
                ? `Mesa finds people who are already in ${organization} on GitHub. Anyone else gets an invitation by email from GitHub.`
                : 'Mesa finds people by their GitHub name.'
            }
          />
        </div>
        <Button
          type="button"
          variant="outline"
          className="mt-[1.375rem]"
          data-testid="access-add"
          disabled={acting || !of.typed.trim()}
          onClick={of.add}
        >
          Add
        </Button>
      </div>
      {of.found.length > 0 && (
        <ul aria-label="Found" className="grid gap-1">
          {of.found.map((person) => (
            <li key={person.who}>
              <Button
                type="button"
                variant="secondary"
                className="w-full justify-between"
                disabled={acting}
                onClick={() => void of.give(person.who)}
              >
                <span className="truncate">{person.name}</span>
                <span className="truncate font-normal text-muted-foreground text-xs">
                  {person.detail}
                </span>
              </Button>
            </li>
          ))}
        </ul>
      )}
      {asks && (
        <div
          role="alert"
          className="grid grid-cols-[minmax(0,1fr)] gap-3 rounded-lg border px-4 py-3 text-sm"
        >
          <p className="break-words">{asks.means}</p>
          <div className="flex flex-wrap gap-2">
            <Button
              type="button"
              size="sm"
              data-testid="access-invite"
              disabled={acting}
              onClick={of.invite}
            >
              {asks.who.includes('@') ? 'Send the invitation' : 'Invite with the right to change'}
            </Button>
            <Button type="button" size="sm" variant="outline" onClick={of.cancel}>
              Do not invite
            </Button>
          </div>
        </div>
      )}
      {access.data ? (
        <ul aria-label="Who gets the shared skills">
          {access.data.people.map(({ who, name, detail, can, invited, expired }) => (
            <GuideRow
              key={who}
              wraps
              title={name}
              line={
                expired
                  ? 'The invitation expired. Remove it and invite again.'
                  : invited
                    ? 'Invited. Can use it after accepting at GitHub.'
                    : detail
              }
            >
              {can === 'manage' ? (
                <Muted size="xs">Manages it</Muted>
              ) : (
                <div className="w-40 shrink-0">
                  <NativeSelect
                    size="sm"
                    aria-label={`What ${name} may do`}
                    value={can}
                    disabled={acting}
                    onChange={(event) => {
                      const next = event.target.value;
                      if (next === 'end') void of.end(who);
                      else if (next === 'use' || next === 'change') void of.give(who, next);
                    }}
                  >
                    {(organization || can === 'use') && (
                      <NativeSelectOption value="use">Can use</NativeSelectOption>
                    )}
                    {(!invited || can === 'change') && (
                      <NativeSelectOption value="change">Can change it</NativeSelectOption>
                    )}
                    <NativeSelectOption value="end">Remove</NativeSelectOption>
                  </NativeSelect>
                </div>
              )}
            </GuideRow>
          ))}
        </ul>
      ) : access.error ? (
        <RetryAlert
          title="Who is in could not be read"
          message={access.error.message}
          onRetry={() => void access.refresh()}
        />
      ) : (
        <Middle>Reading who is in</Middle>
      )}
    </div>
  );
}
