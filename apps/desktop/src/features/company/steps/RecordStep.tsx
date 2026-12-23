import type { CompanyPart } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/ChoiceCards';
import { Muted } from '@/components/Muted';
import { usePlatform } from '@/lib/MesaRoot';
import { Caution } from '../Caution';
import { Question } from '../Question';
import type { CompanyGuide } from '../useCompanyGuide';
import { type Sink, type Tool, ToolFields } from './record/ToolFields';

const PLACES = [
  ['folder', 'Keep it in a folder you share', 'The simplest way.'],
  [
    'tool',
    'Send it to a tool you have',
    'Splunk, Datadog or your own storage. Nobody has tried these yet.',
  ],
] as const;
const HOLDS = 'It holds which sessions ran and what they cost, never what was said.';

/** Whether the company keeps a record of the work, and where. */
export function RecordStep({ guide, part }: { guide: CompanyGuide; part: CompanyPart }) {
  const { pickFolder } = usePlatform();
  const sink = part.answers['audit.sink'] as Sink | undefined;
  const profiles = (part.answers['audit.profiles'] as string[] | undefined) ?? ['work'];
  const [place, setPlace] = useState<'folder' | 'tool'>(sink && !sink.dir ? 'tool' : 'folder');
  const [tool, setTool] = useState<Tool>(
    sink && !sink.dir ? ((sink.kind ?? 'https') as Tool) : 'splunk',
  );
  const [to, setTo] = useState<Sink>(sink ?? {});
  const [keys, setKeys] = useState<[string, string]>(['', '']);
  if (part.picked && part.passed)
    return (
      <Question
        guide={guide}
        title="The record is on"
        why={
          profiles.includes('default')
            ? HOLDS
            : 'It holds which sessions ran and what they cost, in the work profile only. Never what was said.'
        }
        next="Continue"
        onNext={() => guide.next()}
        other={{ label: 'Turn it off', onClick: () => void guide.later('record') }}
      >
        {part.notes.map((note) => (
          <Caution key={note}>{note}</Caution>
        ))}
        <Muted>
          Mesa makes the work profile on each Mac, and sends the record once an hour, also when its
          window is closed.
        </Muted>
      </Question>
    );
  const connect = async (answered: Sink, key?: string) => {
    const answers = { 'audit.sink': answered, 'audit.profiles': profiles };
    if (await guide.set('record', answers)) await guide.attempt('record', key);
  };
  const folder = async () => {
    const dir = await pickFolder();
    if (dir) await connect({ dir });
  };
  const typed = (name: 'url' | 'endpoint' | 'bucket' | 'region') => to[name]?.trim() ?? '';
  const isBucket = tool === 's3';
  const answered: Sink = isBucket
    ? {
        kind: tool,
        endpoint: typed('endpoint'),
        bucket: typed('bucket'),
        region: typed('region'),
        prefix: to.prefix ?? 'mesa-record/',
      }
    : { kind: tool, url: typed('url') };
  const filled = isBucket ? typed('endpoint') && typed('bucket') && typed('region') : typed('url');
  return (
    <Question
      guide={guide}
      title="Do you need a record of the work?"
      why={`Only needed if your company asks for it. ${HOLDS}`}
      given={[place, tool, to, keys]}
      fields={
        place === 'folder'
          ? []
          : ['audit.sink.url', 'audit.sink.bucket', 'audit.sink.region', 'audit.sink.endpoint']
      }
      next={place === 'folder' ? 'Choose the folder' : 'Connect it'}
      working={place === 'folder' ? 'Trying it...' : 'Sending one test line...'}
      disabled={place === 'tool' && !filled}
      onNext={() =>
        void (place === 'folder'
          ? folder()
          : connect(answered, isBucket ? keys.join('\n') : keys[0]))
      }
      other={{
        label: 'Not now',
        always: true,
        onClick: () => void guide.later('record').then((next) => next && guide.next(next)),
      }}
    >
      <ChoiceCards label="Place" value={place} choices={PLACES} onChange={setPlace} />
      {place === 'tool' && (
        <ToolFields
          tool={tool}
          onTool={(next) => {
            setTool(next);
            setKeys(['', '']);
          }}
          to={to}
          onTo={setTo}
          keys={keys}
          onKeys={setKeys}
          wrong={guide.wrong}
        />
      )}
    </Question>
  );
}
