import { Building2, PencilLine, Sparkles, Users } from 'lucide-react';
import { Fragment, type ReactNode, useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';
import { DEFAULT_AVATAR } from '../avatar/avatarId';
import { BotAvatar } from '../avatar/BotAvatar';
import type { Choice, NewBot } from './useNewBot';

/** New bot's left column: From scratch, From my sessions with what was found there, From the company, then the templates by group. */
export function StartList({ bot, onTeam }: { bot: NewBot; onTeam: () => void }) {
  const { choice, templates, suggestions, broken, company } = bot;
  const [search, setSearch] = useState('');
  const words = search.trim().toLowerCase();
  const found = templates.filter(({ name, group, pitch, does }) =>
    [name, group, pitch, ...does].join('\n').toLowerCase().includes(words),
  );
  const entry = (to: Choice, icon: ReactNode, label: string, extra?: ReactNode) => {
    const id = 'id' in to ? to.id : undefined;
    const current =
      (choice?.kind === to.kind && ('id' in choice ? choice.id : undefined) === id) ||
      (to.kind === 'company' && choice?.kind === 'company-bot');
    return (
      <button
        type="button"
        data-testid="new-bot-start"
        data-start={id ?? to.kind}
        aria-current={current || undefined}
        onClick={() => bot.choose(to)}
        className={cn(
          'flex min-h-8 w-full items-center gap-2.5 rounded-md px-2 py-1 text-left text-sm outline-none hover:bg-accent/60 focus-visible:ring-[3px] focus-visible:ring-ring/80',
          current && 'bg-picked font-semibold hover:bg-picked',
        )}
      >
        {icon}
        <span className="min-w-0 flex-1 truncate">{label}</span>
        {extra}
      </button>
    );
  };
  const at = choice && 'id' in choice ? choice.id : undefined;
  const start = templates.find(({ id }) => id === at)?.group;
  const groups = [...new Set(found.map(({ group }) => group))];
  const glyph = 'mx-1 size-4 shrink-0';
  return (
    <nav aria-label="Start from" className="-mx-2 space-y-0.5">
      {entry({ kind: 'scratch' }, <PencilLine aria-hidden className={glyph} />, 'From scratch')}
      {entry({ kind: 'sessions' }, <Sparkles aria-hidden className={glyph} />, 'From my sessions')}
      {suggestions.length > 0 && (
        <ul aria-label="Suggested from my sessions" className="ml-3">
          {suggestions.map(({ id, template }) => (
            <li key={id}>
              {entry(
                { kind: 'suggestion', id },
                <BotAvatar avatar={template.avatar ?? DEFAULT_AVATAR} size={24} />,
                template.name,
              )}
            </li>
          ))}
        </ul>
      )}
      <button
        type="button"
        data-testid="new-bot-team"
        onClick={onTeam}
        className="flex min-h-8 w-full items-center gap-2.5 rounded-md px-2 py-1 text-left text-sm outline-none hover:bg-accent/60 focus-visible:ring-[3px] focus-visible:ring-ring/80"
      >
        <Users aria-hidden className={glyph} /> A team
      </button>
      {company.bots.length > 0 &&
        entry(
          { kind: 'company' },
          <Building2 aria-hidden className={glyph} />,
          `From ${company.company}`,
        )}
      {templates.length > 0 && (
        <section aria-label="Templates" className="!mt-2 border-t pt-2">
          <h3 className="px-2 font-semibold text-[13px]">Templates</h3>
          <FilterField
            label="Search templates"
            placeholder="Search templates"
            className="mx-2 my-1.5"
            value={search}
            onChange={setSearch}
          />
          {!found.length && (
            <Muted size="xs" className="px-2 py-1">
              No template matches
            </Muted>
          )}
          {groups.map((group) => (
            <FoldGroup
              // Opens once what the dialog starts on is known, and while it holds what was searched for.
              key={`${group}${choice ? '' : ' reading'}${words && ' found'}`}
              name={group}
              count={found.filter((template) => template.group === group).length}
              folded={!words && group !== start}
              className="px-2 pt-1"
            >
              <div className="-mx-2 space-y-0.5">
                {found
                  .filter((template) => template.group === group)
                  .map((template) => (
                    <Fragment key={template.id}>
                      {entry(
                        { kind: 'template', id: template.id },
                        <BotAvatar avatar={template.avatar ?? DEFAULT_AVATAR} size={24} />,
                        template.name,
                        !bot.checking && !template.available && (
                          <span className="text-xs text-muted-foreground">
                            <span className="sr-only">, </span>Setup
                          </span>
                        ),
                      )}
                    </Fragment>
                  ))}
              </div>
            </FoldGroup>
          ))}
        </section>
      )}
      {broken.map(({ file, why }) => (
        <Muted key={file} size="xs" className="break-words px-2">
          Skipped {file}: {why}
        </Muted>
      ))}
    </nav>
  );
}
