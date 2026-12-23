import type { CompanyPart, CompanySetup } from '@mesa/core';
import { AGENT_LABELS, AGENT_NAMES, type Agent } from '@mesa/core/browser';
import { useState } from 'react';
import { ExternalLink } from '@/components/ExternalLink';
import { FoldGroup } from '@/components/FoldGroup';
import { Muted } from '@/components/Muted';
import { CheckRows } from '../CheckRows';
import { GuideStep } from '../GuideStep';
import type { CompanyGuide } from '../useCompanyGuide';

const WAYS = [
  { id: 'ask', title: 'Agents ask before they act', line: 'Nobody can turn the questions off.' },
  { id: 'strict', title: 'Check risky commands more strictly' },
] as const;
const MORE = [
  { id: 'phone.pairing', title: 'Mesa on the phone' },
  { id: 'slack.enabled', title: 'Slack' },
  { id: 'bots.enabled', title: 'Bots' },
  { id: 'feedback', title: 'Feedback to the makers of Mesa' },
  { id: 'logs.cloud', title: 'Cloud Logs' },
] as const;

/** Which agents people can start, and how those behave. */
export function RulesStep(props: { guide: CompanyGuide; setup: CompanySetup; part: CompanyPart }) {
  const { guide, setup } = props;
  const { answers } = props.part;
  const [agents, setAgents] = useState<Agent[]>(
    (answers['agents.allowed'] as Agent[] | undefined) ?? [...AGENT_NAMES],
  );
  const [ways, setWays] = useState([
    ...(setup.ask ? (['ask'] as const) : []),
    ...(answers.guardrail === 'strict' ? (['strict'] as const) : []),
  ]);
  const [more, setMore] = useState(MORE.map(({ id }) => id).filter((id) => answers[id] !== false));
  return (
    <GuideStep
      guide={guide}
      title="What may agents do?"
      given={[agents, ways, more]}
      onSubmit={() =>
        void guide.answer('rules', {
          ask: ways.includes('ask'),
          ...(ways.includes('strict') && { guardrail: 'strict' }),
          // All of them is no rule, so a new agent is not shut out.
          ...(agents.length < AGENT_NAMES.length && { 'agents.allowed': agents }),
          ...Object.fromEntries(
            MORE.filter(({ id }) => !more.includes(id)).map(({ id }) => [id, false]),
          ),
        })
      }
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
      <CheckRows label="How agents work" rows={WAYS} on={ways} onChange={setWays} />
      <FoldGroup name="What else may people use?" folded={more.length === MORE.length}>
        <CheckRows label="What else people may use" rows={MORE} on={more} onChange={setMore} />
      </FoldGroup>
      <Muted size="xs">
        This holds for agents started in Mesa. In a plain terminal they follow their own company
        settings:{' '}
        <ExternalLink href="https://code.claude.com/docs/en/settings">Claude Code</ExternalLink>,{' '}
        <ExternalLink href="https://developers.openai.com/codex/enterprise/managed-configuration">
          Codex
        </ExternalLink>
        .
      </Muted>
    </GuideStep>
  );
}
