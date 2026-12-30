import type { PrDetail } from '@mesa/core';
import { Bot } from 'lucide-react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { agentWord } from '@/features/models/agentWord';
import { Entry } from '../cards/Entry';
import { SaidText } from '../cards/SaidText';

type Verdict = NonNullable<PrDetail['threads'][number]['verdict']>;

const FOUND: Record<Verdict['state'], string> = {
  addressed: 'It is addressed.',
  partly: 'It is partly addressed.',
  not: 'It is not addressed.',
};

/** What a review session said of a thread on the new code, as the last of its conversation. */
export function CheckedEntry({ verdict }: { verdict: Verdict }) {
  // One kept before Mesa wrote down whose it is does not say.
  const who = verdict.agent ? agentWord(verdict.agent) : 'The agent';
  return (
    <Entry
      face={<PersonAvatar icon={Bot} size="lg" />}
      head={
        <span className="font-semibold first-letter:uppercase">{who} checked the new code</span>
      }
    >
      <SaidText text={verdict.note ?? FOUND[verdict.state]} />
    </Entry>
  );
}
