import type { CompanyPart, CompanySetup } from '@mesa/core';
import { AGENT_LABELS, AGENT_NAMES, type Agent } from '@mesa/core/browser';
import { useState } from 'react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { CheckRows } from '../CheckRows';
import { Question } from '../Question';
import type { CompanyGuide } from '../useCompanyGuide';

const WAYS = [
  {
    id: 'ask',
    title: 'Ask before they act',
    line: 'A person says yes before an agent changes something.',
  },
  {
    id: 'strict',
    title: 'Check risky commands more strictly',
    line: 'Mesa stops and asks about commands that can delete or break things.',
  },
] as const;
const MORE = [
  { id: 'phone.pairing', title: 'Mesa on the phone' },
  { id: 'slack.enabled', title: 'Slack' },
  { id: 'bots.enabled', title: 'Bots' },
  { id: 'feedback', title: 'Feedback to the makers of Mesa' },
  { id: 'logs.cloud', title: 'Cloud Logs' },
] as const;

/** Which agents people can start, and how careful those are. */
export function RulesStep(props: { guide: CompanyGuide; setup: CompanySetup; part: CompanyPart }) {
  const { guide, setup } = props;
  const { answers } = props.part;
  // The safe ones are on until something was answered.
  const fresh = Object.keys(answers).length === 0;
  const [agents, setAgents] = useState<Agent[]>(
    (answers['agents.allowed'] as Agent[] | undefined) ?? [...AGENT_NAMES],
  );
  const [ways, setWays] = useState([
    ...(fresh || setup.ask ? (['ask'] as const) : []),
    ...(fresh || answers.guardrail === 'strict' ? (['strict'] as const) : []),
  ]);
  const [more, setMore] = useState(MORE.map(({ id }) => id).filter((id) => answers[id] !== false));
  const all = agents.length === AGENT_NAMES.length;
  const answer = () => {
    // Nothing is decided for anyone, so there is no rule.
    const none = all && ways.length === 0 && more.length === MORE.length;
    return none
      ? guide.notNow('rules')
      : guide.onward(
          guide.set('rules', {
            ask: ways.includes('ask'),
            ...(ways.includes('strict') && { guardrail: 'strict' }),
            // All of them is no rule, so a new agent is not shut out.
            ...(!all && { 'agents.allowed': agents }),
            ...Object.fromEntries(
              MORE.filter(({ id }) => !more.includes(id)).map(({ id }) => [id, false]),
            ),
          }),
        );
  };
  return (
    <Question
      guide={guide}
      title="What may agents do?"
      why="The safe choices are already on. Nobody can change them on their own Mac."
      given={[agents, ways, more]}
      next="Continue"
      onNext={() => void answer()}
    >
      <div className="grid gap-2">
        <p className="font-medium text-sm">Agents people can start</p>
        <CheckRows
          label="Agents people can start"
          rows={AGENT_NAMES.map((id) => ({ id, title: AGENT_LABELS[id] }))}
          on={agents}
          onChange={setAgents}
        />
      </div>
      <div className="grid gap-2">
        <p className="font-medium text-sm">How careful they are</p>
        <CheckRows label="How careful they are" rows={WAYS} on={ways} onChange={setWays} />
      </div>
      <FoldGroup name="What else may people use?" folded={more.length === MORE.length}>
        <CheckRows label="What else people may use" rows={MORE} on={more} onChange={setMore} />
      </FoldGroup>
      <Muted size="xs">This is for agents started in Mesa, not in a plain terminal.</Muted>
    </Question>
  );
}
