import type { Advice } from '@mesa/core';
import { plainLine } from '@mesa/core/browser';
import { ChevronDown, ChevronRight, Pencil } from 'lucide-react';
import { useId, useState } from 'react';
import { AgoTime } from '@/components/figures/AgoTime';
import { FactList } from '@/components/lists/FactList';
import { warningOf } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { AnswerField } from '@/features/sessions/answer/AnswerField';
import { forgetAnswer } from '@/features/sessions/answer/answerDraft';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { AdviceSubject, askerOf } from '../../advisor/AdviceSubject';
import type { BotWork } from '../useBotWork';
import { HomeRow, RowValue } from './HomeRow';

const STATES: Record<Advice['state'], string> = {
  waiting: 'Waiting',
  // The person never answered it: a newer review of the same pull request took its place.
  'needs-you': 'Replaced',
  answered: 'Answered',
  go: 'Go',
  change: 'Change',
  'signed-off': 'Signed off',
  changes: 'Changes',
};
/** How many rows show before the rest is asked for. */
const FIRST = 10;

/** What an advisor was asked, newest first: each opens to its answer, why, and the person's Correct. */
export function AdviceRows({ entries, work }: { entries: readonly Advice[]; work: BotWork }) {
  const [all, setAll] = useState(false);
  return (
    <>
      <ul>
        {(all ? entries : entries.slice(0, FIRST)).map((entry) => (
          <AdviceRow key={entry.id} entry={entry} work={work} />
        ))}
      </ul>
      {!all && entries.length > FIRST && (
        <Button size="xs" variant="ghost" onClick={() => setAll(true)}>
          Show {entries.length - FIRST} more
        </Button>
      )}
    </>
  );
}

function AdviceRow({ entry, work }: { entry: Advice; work: BotWork }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const Chevron = open ? ChevronDown : ChevronRight;
  const about =
    entry.kind === 'pull-request'
      ? `#${entry.pr} ${entry.title ?? ''}`
      : plainLine(entry.text ?? '');
  return (
    <li data-testid="advice-row" data-id={entry.id}>
      <HomeRow
        mark={<Chevron aria-hidden className="text-muted-foreground" />}
        title={about}
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen(!open)}
      >
        <RowValue>
          {entry.correction ? 'Corrected' : entry.person ? 'You decided' : STATES[entry.state]}
        </RowValue>
        <AgoTime at={entry.at} />
      </HomeRow>
      {open && <AdviceDetail id={id} entry={entry} work={work} />}
    </li>
  );
}

function AdviceDetail({ id, entry, work }: { id: string; entry: Advice; work: BotWork }) {
  const run = useRun();
  const { act } = useAct();
  const [correcting, setCorrecting] = useState(false);
  const by = entry.reviewer;
  const facts = [
    ['Asked by', askerOf(entry, work.sessions)],
    ['Answer', entry.answer],
    ['Why', entry.reason],
    ['Correction', entry.correction?.text],
    ['Answered on', by && [by.agent, by.model].filter(Boolean).join(', ')],
  ] as const;
  // What the advisor settled by itself; the person does not correct themselves.
  const its = !entry.person && entry.state !== 'waiting' && entry.state !== 'needs-you';
  return (
    <div id={id} className="mb-2 ml-3 grid gap-2 border-l py-1 pl-4 text-sm">
      <AdviceSubject entry={entry} />
      <FactList wide facts={facts} />
      {its && !correcting && (
        <Button
          size="xs"
          variant="outline"
          className="justify-self-start"
          onClick={() => setCorrecting(true)}
        >
          <Pencil aria-hidden /> Correct
        </Button>
      )}
      {its && correcting && (
        <AnswerField
          to={`${entry.id}.correct`}
          autoFocus
          label={`Correct ${entry.id}`}
          placeholder="Say what is right"
          onAnswer={(correction) =>
            act(async () => {
              const done = await run('advisor.correct', { id: entry.id, correction });
              if (done) {
                forgetAnswer(`${entry.id}.correct`);
                setCorrecting(false);
              }
              await work.refresh();
              return done && warningOf(done);
            })
          }
        />
      )}
    </div>
  );
}
