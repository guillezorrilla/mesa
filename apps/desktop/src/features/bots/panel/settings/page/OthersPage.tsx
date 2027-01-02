import { Muted } from '@/components/text/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { Switch } from '@/components/ui/switch';
import { BotAvatar } from '../../../avatar/BotAvatar';
import { botLabel } from '../../../botName';
import { SettingLine } from '../../../edit/SettingLine';
import type { PageProps } from '../settingsWork';

/** What the bot may do with the person's other bots: see how they stand, and ask the picked ones. */
export function OthersPage({ bots, work, draft }: PageProps) {
  const { words, edit } = draft;
  const label = botLabel(work.bot.name);
  const others = (bots.bots ?? []).filter(({ id }) => id !== work.bot.id);
  const picked = words.passTo.split(',').filter(Boolean);
  return (
    <>
      <SettingLine
        label="See how the other bots stand"
        htmlFor="bot-overview"
        hint="Titles and states: what waits on you, is stuck, is worked on or is done. Never their chats or memory."
        waits={draft.waits('overview')}
        control={
          <Switch
            id="bot-overview"
            checked={words.overview === 'true'}
            onCheckedChange={(on) => edit({ overview: String(on) })}
          />
        }
      />
      <section aria-label="Bots it may ask" className="space-y-1.5">
        <h3 className="text-sm">Bots it may ask</h3>
        <Muted size="xs">
          {label} can pass a request to these. Each works on it at its own cost, and never takes{' '}
          {label}'s words as your approval.
        </Muted>
        {others.length ? (
          <ul>
            {others.map((bot) => (
              <li key={bot.id} className="flex min-h-10 items-center gap-3 text-sm">
                <Checkbox
                  id={`bot-pass-${bot.id}`}
                  checked={picked.includes(bot.id)}
                  onCheckedChange={(on) =>
                    edit({
                      passTo: others
                        .map(({ id }) => id)
                        .filter((id) => (id === bot.id ? on === true : picked.includes(id)))
                        .join(','),
                    })
                  }
                />
                <label
                  htmlFor={`bot-pass-${bot.id}`}
                  className="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5 py-2"
                >
                  <BotAvatar avatar={bot.avatar} size={24} />
                  <span className="truncate">{botLabel(bot.name)}</span>
                </label>
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-sm">There is no other bot yet.</p>
        )}
      </section>
    </>
  );
}
