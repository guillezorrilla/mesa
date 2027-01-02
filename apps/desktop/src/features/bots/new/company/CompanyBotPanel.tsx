import { ArrowLeft, Pencil } from 'lucide-react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { AS_TYPED } from '@/lib/text/asTyped';
import { DEFAULT_AVATAR } from '../../avatar/avatarId';
import { BotAvatar } from '../../avatar/BotAvatar';
import { BotFileContents } from '../../share/BotFileContents';
import { LeftOut } from '../../share/LeftOut';
import type { NewBot } from '../useNewBot';

/** A company bot before it is installed: its name here, all of its file, and what this Mac leaves out. */
export function CompanyBotPanel({ bot }: { bot: NewBot }) {
  const { company } = bot;
  const { look } = company;
  return (
    <div className="space-y-5" data-testid="company-bot-look">
      <Button
        type="button"
        variant="ghost"
        size="sm"
        className="-ml-2"
        onClick={() => bot.choose({ kind: 'company' })}
      >
        <ArrowLeft aria-hidden /> All bots of {company.company}
      </Button>
      <div className="flex items-start gap-5">
        <BotAvatar avatar={company.open?.avatar ?? DEFAULT_AVATAR} size={64} />
        <div className="min-w-0 flex-1 space-y-1.5 pt-1">
          <div className="flex w-fit max-w-full items-center gap-2 border-b border-dashed border-muted-foreground/50 focus-within:border-ring focus-within:border-solid">
            <input
              {...AS_TYPED}
              id="new-bot-name"
              aria-label="Name"
              aria-invalid={!!bot.wrong}
              aria-describedby="new-bot-name-note"
              className="field-sizing-content min-w-24 max-w-full bg-transparent pb-1 font-semibold text-xl outline-none"
              value={bot.typed}
              onChange={(event) => bot.edit({ name: event.target.value })}
            />
            <Pencil aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
          </div>
          <Muted id="new-bot-name-note">
            {bot.wrong ??
              'It starts with every rule switched off, asks before it acts, and runs on your plan.'}
          </Muted>
        </div>
      </div>
      {!bot.wrong && <ErrorLine className="break-words">{company.refused}</ErrorLine>}
      {look ? (
        <>
          <BotFileContents file={look.contents} wakes={look.wakes ?? []} />
          <LeftOut skipped={look.skipped} />
          <details className="text-sm">
            <summary className="cursor-pointer text-muted-foreground">
              The file, word for word
            </summary>
            <pre className="mt-2 overflow-x-auto whitespace-pre-wrap break-words rounded-md border p-3 font-mono text-xs">
              {JSON.stringify(look.contents, null, 2)}
            </pre>
          </details>
        </>
      ) : (
        !company.refused && <Muted>Reading the bot...</Muted>
      )}
    </div>
  );
}
