import type { DashboardVersion } from '@mesa/core';
import { useState } from 'react';
import { ExternalLink } from '@/components/ExternalLink';
import { MarkdownView } from '@/components/MarkdownView';
import { Muted } from '@/components/Muted';
import { SegmentedControl } from '@/components/SegmentedControl';
import { useToast, warningOf } from '@/components/Toast';
import { Button } from '@/components/ui/button';
import { PROSE } from '@/features/vault/NoteMarkdown';
import { useAct } from '@/lib/useAct';
import { useCommand, useRun } from '@/lib/useCommand';
import { useSessionEvents } from '@/lib/useSessionEvents';
import { since } from '../botActivity';
import { botLabel } from '../botName';
import type { BotWork } from './useBotWork';

/** Puts `text` in the chat's composer; false when it holds a draft. */
export type Suggest = (text: string) => boolean;

const PROMPTS = [
  'Bring your dashboard up to date',
  'What changed since yesterday?',
  'What are you waiting on?',
];

const day = (at: string) => {
  const said = since(at, Date.now());
  return said === 'today' ? said : `on ${said}`;
};
const time = (at: string) =>
  new Date(at).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });

/**
 * The page the bot writes for the person, drawn as Markdown. What it wrote since they kept one is
 * a draft, shown in its place until they keep or discard it.
 */
export function DashboardTab({ work, suggest }: { work: BotWork; suggest?: Suggest }) {
  const { name } = work.bot;
  const { data, error, refresh } = useCommand('bots.dashboard', { name });
  useSessionEvents(() => void refresh());
  const run = useRun();
  const toast = useToast();
  const { act, acting } = useAct();
  const [picked, setPicked] = useState<'draft' | 'kept'>('draft');
  const shown = data?.draft && (picked === 'draft' || !data.kept) ? 'draft' : 'kept';
  const version: DashboardVersion | null | undefined = data?.[shown];
  const answer = (how: 'bots.dashboardKeep' | 'bots.dashboardDiscard') =>
    void act(async () => {
      const done = await run(how, { name });
      await refresh();
      return warningOf(done);
    });
  return (
    <div className="flex min-h-full flex-col">
      <div className="flex-1 space-y-4 p-4">
        {data?.draft && data.kept && (
          <SegmentedControl<'draft' | 'kept'>
            label="Version"
            className="w-fit"
            options={[
              ['draft', 'Draft'],
              ['kept', 'Kept'],
            ]}
            value={shown}
            onChange={setPicked}
          />
        )}
        {data?.kept?.at && <Muted size="xs">Kept {day(data.kept.at)}</Muted>}
        {error && !data && (
          <p role="alert" className="text-destructive text-sm">
            {error.message}
          </p>
        )}
        {version ? (
          <div data-testid="bot-dashboard" className={PROSE}>
            <MarkdownView
              gfm
              text={version.text}
              link={(href, children) =>
                /^https?:/.test(href) ? (
                  <ExternalLink href={href}>{children}</ExternalLink>
                ) : undefined
              }
            />
          </div>
        ) : (
          data && (
            <Muted>
              {botLabel(name)} has no dashboard yet. Ask it for one, and what it writes shows here
              as a draft.
            </Muted>
          )
        )}
        {suggest && (
          <section aria-label="Suggested prompts" className="flex flex-wrap gap-1.5">
            {PROMPTS.map((prompt) => (
              <Button
                key={prompt}
                size="xs"
                variant="outline"
                onClick={() =>
                  suggest(prompt) || toast('Your message has a draft: send or clear it first')
                }
              >
                {prompt}
              </Button>
            ))}
          </section>
        )}
      </div>
      {shown === 'draft' && data?.draft && (
        <footer className="sticky bottom-0 flex items-center gap-2 border-t bg-card px-4 py-3">
          <Muted size="xs" className="min-w-0 flex-1">
            Draft by {botLabel(name)}
            {data.draft.at && `, ${since(data.draft.at, Date.now())} ${time(data.draft.at)}`}
          </Muted>
          <Button
            size="sm"
            variant="outline"
            disabled={acting}
            onClick={() => answer('bots.dashboardDiscard')}
          >
            Discard
          </Button>
          <Button size="sm" disabled={acting} onClick={() => answer('bots.dashboardKeep')}>
            Keep
          </Button>
        </footer>
      )}
    </div>
  );
}
