import { Check, Clock, Zap } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { AutomationRuleDialog } from '@/features/automations/rules/AutomationRuleDialog';
import { useCommand } from '@/lib/calls/useCommand';
import { botLabel } from '../botName';
import { AskLine } from '../panel/connectors/AskLine';
import { SlackSetupDialog } from '../panel/connectors/slack/SlackSetupDialog';
import type { Suggest } from '../panel/DashboardTab';
import type { BotWork } from '../panel/useBotWork';
import { TourNote } from './TourNote';
import { type BotsTour, useBotsTourContext } from './useBotsTour';

const TRY = 'What can you do for me here? Answer in three short lines.';
const MORNING = 'What needs me today? List at most three things, the most urgent first.';

/** The bots tour over the bot's panel, which shows the tab or setting each step is about. */
export function TourCard({ work, suggest }: { work: BotWork; suggest?: Suggest }) {
  const tour = useBotsTourContext();
  const step = tour?.stepOf(work.bot.name);
  if (!tour || !step) return null;
  const props = { tour, work, name: botLabel(work.bot.name) };
  return (
    <div className="px-4 pb-3">
      {step === 'chat' && <ChatStep {...props} suggest={suggest} />}
      {step === 'schedule' && <ScheduleStep {...props} />}
      {step === 'slack' && <SlackStep {...props} />}
      {step === 'events' && <EventsStep {...props} />}
    </div>
  );
}
type StepProps = { tour: BotsTour; work: BotWork; name: string };

function ChatStep({ tour, name, suggest }: StepProps & { suggest?: Suggest }) {
  return (
    <TourNote
      step="chat"
      title={`Say hi to ${name}`}
      onEnd={tour.end}
      actions={
        <>
          {suggest && (
            <Button size="sm" variant="outline" onClick={() => suggest(TRY)}>
              Write a first question
            </Button>
          )}
          <Button size="sm" onClick={() => tour.go('schedule')}>
            Continue
          </Button>
        </>
      }
    >
      <Muted>
        This is its chat: one conversation that stays, and it remembers what matters. Its model and
        mode are under the box.
      </Muted>
    </TourNote>
  );
}

function ScheduleStep({ tour, work, name }: StepProps) {
  const [adding, setAdding] = useState(false);
  const [added, setAdded] = useState(false);
  const { bot } = work;
  return (
    <TourNote
      step="schedule"
      title={added ? 'Its routine is set' : `Give ${name} a routine`}
      onEnd={tour.end}
      actions={
        <>
          {!added && (
            <Button size="sm" variant="outline" onClick={() => setAdding(true)}>
              Set up a morning question
            </Button>
          )}
          <Button size="sm" onClick={() => tour.go('slack')}>
            Continue
          </Button>
        </>
      }
    >
      {added ? (
        <>
          <Muted>Each run starts with a line like this in its chat, then the answer.</Muted>
          <p className="flex items-center gap-2 text-muted-foreground">
            <Clock aria-hidden className="size-4 shrink-0" /> Scheduled · 9:00 AM
          </p>
        </>
      ) : (
        <Muted>
          An automation asks it something on a schedule, or when something happens, like a failed
          check. Start with one question every weekday at 9:00. Each run uses your plan.
        </Muted>
      )}
      {adding && (
        <AutomationRuleDialog
          bot={bot.name}
          project={bot.project}
          start={{ name: `${bot.name} morning`, cron: '0 9 * * 1-5', prompt: MORNING }}
          onClose={() => setAdding(false)}
          onChanged={() => {
            setAdded(true);
            void work.refresh();
          }}
        />
      )}
    </TourNote>
  );
}

function SlackStep({ tour, work, name }: StepProps) {
  const slack = useCommand('slack.status');
  const [setup, setSetup] = useState(false);
  const connected = slack.data?.status === 'connected';
  const app = (slack.data?.connected && slack.data.bot.name) || 'Mesa';
  return (
    <TourNote
      step="slack"
      title={connected ? `Ask ${name} from Slack` : `Connect Slack, and ask ${name} from anywhere`}
      onEnd={tour.end}
      actions={
        <>
          {slack.data && !connected && (
            <Button size="sm" onClick={() => setSetup(true)}>
              Connect Slack
            </Button>
          )}
          <Button
            size="sm"
            variant={connected ? 'default' : 'outline'}
            onClick={() => tour.go('events')}
          >
            Continue
          </Button>
        </>
      }
    >
      {connected ? (
        <Muted className="flex items-center gap-1.5">
          <Check aria-hidden className="size-4 shrink-0 text-state-idle" /> Slack is connected, for
          every bot. Send this in a channel the app is in:
        </Muted>
      ) : (
        <Muted>
          Ask from your phone or in a team channel. It works on your Mac and answers in the thread.
          Connecting takes about 5 minutes, once for every bot. Then you write:
        </Muted>
      )}
      <ul>
        <AskLine words={`@${app} ${work.bot.name}`} after=" what needs me today?" />
      </ul>
      {!connected && <Muted size="xs">Only you can ask, until you add other people.</Muted>}
      {setup && slack.data && (
        <SlackSetupDialog
          slack={slack.data}
          onConnected={slack.refreshEverywhere}
          onClose={() => setSetup(false)}
        />
      )}
    </TourNote>
  );
}

function EventsStep({ tour, work, name }: StepProps) {
  return (
    <TourNote
      step="events"
      title="Ask it where the work is"
      onEnd={tour.end}
      actions={
        <Button size="sm" onClick={tour.end}>
          Done
        </Button>
      }
    >
      <Muted>Comment on a pull request or a ticket, and {name} answers there:</Muted>
      <ul>
        <AskLine words={`@mesa ${work.bot.name}`} after=" is this safe to merge?" />
      </ul>
      <Muted>Each ask also shows in its chat, with where it came from:</Muted>
      <p className="flex items-center gap-2 text-muted-foreground">
        <Zap aria-hidden className="size-4 shrink-0" /> GitHub · Asked on PR #42
      </p>
      <Muted size="xs">Connectors, below, shows which places are ready.</Muted>
    </TourNote>
  );
}
