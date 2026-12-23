import type { CompanyPart } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/ChoiceCards';
import { ExternalLink } from '@/components/ExternalLink';
import { GuideField } from '../GuideField';
import { Question } from '../Question';
import type { CompanyGuide } from '../useCompanyGuide';
import { ServerWorks } from './server/ServerWorks';

const URL = 'broker.url';
const GUIDE =
  'https://github.com/guillezorrilla/mesa/blob/main/docs/broker.md#a-broker-of-your-own';
const CHOICES = [
  ['mesa', "Mesa's", 'We suggest this one. It costs nothing, and there is nothing to set up.'],
  ['own', 'Our own', 'Runs in your own Cloudflare account. Cloudflare bills you, not Mesa.'],
] as const;

/** Whose Broker the company's Macs use. One of its own is asked before its address is kept. */
export function ServerStep({ guide, part }: { guide: CompanyGuide; part: CompanyPart }) {
  const kept = part.answers[URL] as string | undefined;
  const [whose, setWhose] = useState<'mesa' | 'own'>('mesa');
  const [url, setUrl] = useState(kept ?? '');
  if (part.picked && part.passed && kept)
    return (
      <ServerWorks
        guide={guide}
        part={part}
        url={kept}
        onMesas={() => {
          setWhose('mesa');
          void guide.later('server');
        }}
      />
    );
  const own = whose === 'own';
  return (
    <Question
      guide={guide}
      title="Whose server should Mesa use?"
      why="It passes on shared sessions, phones and sign-ins to ticket tools. It cannot read your sessions."
      given={[whose, url]}
      fields={[URL]}
      next="Continue"
      working={own ? 'Asking your server...' : undefined}
      disabled={own && !url.trim()}
      onNext={() =>
        void (own
          ? guide.set('server', { [URL]: url.trim() })
          : guide.later('server').then((next) => next && guide.next(next)))
      }
    >
      <ChoiceCards label="Server" value={whose} choices={CHOICES} onChange={setWhose} />
      {own && (
        <GuideField
          field={URL}
          label="Its address"
          placeholder="https://mesa-company-broker.larkfield.workers.dev"
          value={url}
          onValue={setUrl}
          wrong={guide.wrong}
          hint={<ExternalLink href={GUIDE}>How to set one up</ExternalLink>}
        />
      )}
    </Question>
  );
}
