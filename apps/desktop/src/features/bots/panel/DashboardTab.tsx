import type { DashboardVersion } from '@mesa/core';
import { LayoutDashboard } from 'lucide-react';
import { useState } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { CenteredState } from '@/components/status/CenteredState';
import { ErrorLine } from '@/components/status/ErrorLine';
import { useToast } from '@/components/status/Toast';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Muted } from '@/components/text/Muted';
import { PROSE } from '@/components/text/prose';
import { Button } from '@/components/ui/button';
import { useChange } from '@/lib/calls/useChange';
import { useCommand } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { clock } from '@/lib/time/clock';
import { useNow } from '@/lib/time/useNow';
import { botLabel } from '../botName';
import { since } from '../when';
import type { BotWork } from './useBotWork';

/** Puts `text` in the chat's composer; false when it holds a draft. */
export type Suggest = (text: string) => boolean;

const FIRST =
  'Make your dashboard: what you work on, what waits on me and what changed. Keep it short.';
const PROMPTS = [
  'Bring your dashboard up to date',
  'What changed since yesterday?',
  'What are you waiting on?',
];

const day = (at: string, now: number) => {
  const said = since(at, now);
  return said === 'today' ? said : `on ${said}`;
};

/**
 * The page the bot writes for the person, drawn as Markdown. What it wrote since they kept one is
 * a draft, shown in its place until they keep or discard it.
 */
export function DashboardTab({ work, suggest }: { work: BotWork; suggest?: Suggest }) {
  const now = useNow();
  const { name } = work.bot;
  const { data, error, refresh } = useCommand('bots.dashboard', { name });
  useSessionEvents(() => void refresh());
  const toast = useToast();
  const { change, acting } = useChange(refresh);
  const [picked, setPicked] = useState<'draft' | 'kept'>('draft');
  const shown = data?.draft && (picked === 'draft' || !data.kept) ? 'draft' : 'kept';
  const version: DashboardVersion | null | undefined = data?.[shown];
  const ask = (prompt: string) => {
    if (!suggest?.(prompt)) toast('Your message has a draft: send or clear it first');
  };
  if (data && !version)
    return (
      <CenteredState
        icon={LayoutDashboard}
        title="No dashboard yet"
        message={`A page ${botLabel(name)} writes for you and keeps up to date. It shows here as a draft first.`}
        action={
          suggest && (
            <Button size="sm" variant="outline" onClick={() => ask(FIRST)}>
              Ask for a dashboard
            </Button>
          )
        }
      />
    );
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
        {data?.kept?.at && <Muted size="xs">Kept {day(data.kept.at, now)}</Muted>}
        {error && !data && <ErrorLine>{error.message}</ErrorLine>}
        {version && (
          <div data-testid="bot-dashboard" className={PROSE}>
            <MarkdownView
              text={version.text}
              link={(href, children) =>
                /^https?:/.test(href) ? (
                  <ExternalLink href={href}>{children}</ExternalLink>
                ) : undefined
              }
            />
          </div>
        )}
        {suggest && version && (
          <section aria-label="Suggested prompts" className="flex flex-wrap gap-1.5">
            {PROMPTS.map((prompt) => (
              <Button key={prompt} size="xs" variant="outline" onClick={() => ask(prompt)}>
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
            {data.draft.at && `, ${since(data.draft.at, now)} ${clock(data.draft.at)}`}
          </Muted>
          <Button
            size="sm"
            variant="outline"
            disabled={acting}
            onClick={() => void change('bots.dashboardDiscard', { name })}
          >
            Discard
          </Button>
          <Button
            size="sm"
            disabled={acting}
            onClick={() => void change('bots.dashboardKeep', { name })}
          >
            Keep
          </Button>
        </footer>
      )}
    </div>
  );
}
