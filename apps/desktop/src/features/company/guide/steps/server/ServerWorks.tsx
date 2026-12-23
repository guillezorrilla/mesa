import type { CompanyPart, CompanyServer } from '@mesa/core';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useOptional } from '@/lib/calls/useCommand';
import { listed } from '@/lib/text/listed';
import { Caution } from '../../Caution';
import { GuideRow } from '../../GuideRow';
import { Question } from '../../Question';
import type { CompanyGuide } from '../../useCompanyGuide';

const rows = (server: CompanyServer): [title: string, line: string][] => [
  [
    'Shared sessions',
    server.shareMaxBytes === null
      ? 'Not set up'
      : `Up to ${Math.floor(server.shareMaxBytes / 1000)} KB each`,
  ],
  [
    'Ticket tools',
    server.sources.length ? listed.format(server.sources.map(({ label }) => label)) : 'None set up',
  ],
  ['The phone', server.phone ? 'Set up' : 'Not set up'],
];

/** The company's own server answered: which of its parts are set up now, and what people do again. */
export function ServerWorks(props: {
  guide: CompanyGuide;
  part: CompanyPart;
  url: string;
  onMesas: () => void;
}) {
  const { guide, part } = props;
  const { data, error, refresh } = useOptional('company.check', {
    team: guide.team,
    part: 'server',
  });
  const server = data?.server;
  return (
    <Question
      guide={guide}
      title={error ? 'Your server does not answer now' : 'Your server works'}
      why={props.url.replace('https://', '')}
      next="Continue"
      onNext={() => guide.next()}
      other={{ label: "Use Mesa's", onClick: props.onMesas }}
    >
      {server && (
        <ul data-testid="company-server">
          {rows(server).map(([title, line]) => (
            <GuideRow key={title} title={title} line={line} />
          ))}
        </ul>
      )}
      {!server && !error && <Muted>Asking what is set up...</Muted>}
      {error && (
        <div className="flex items-center justify-between gap-3">
          <ErrorLine className="min-w-0 break-words">{error.message}</ErrorLine>
          <Button type="button" size="sm" variant="outline" onClick={() => void refresh()}>
            Try again
          </Button>
        </div>
      )}
      <Caution>
        <ul className="grid gap-1.5">
          {part.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      </Caution>
    </Question>
  );
}
