import type { PrDetail } from '@mesa/core';
import { Bot } from 'lucide-react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { Entry } from './Entry';
import { SaidText } from './SaidText';

type Verdict = NonNullable<PrDetail['threads'][number]['verdict']>;

const FOUND: Record<Verdict['state'], string> = {
  addressed: 'It is addressed.',
  partly: 'It is partly addressed.',
  not: 'It is not addressed.',
};

/** What a review session said of a thread on the new code, as the last of its conversation. */
export function CheckedEntry(props: {
  verdict: Verdict;
  /** The agent of that session. */
  who: string;
}) {
  const { verdict } = props;
  return (
    <Entry
      face={<PersonAvatar icon={Bot} size="lg" />}
      head={
        <span className="font-semibold first-letter:uppercase">
          {props.who} checked the new code
        </span>
      }
    >
      <SaidText text={verdict.note ?? FOUND[verdict.state]} />
    </Entry>
  );
}
