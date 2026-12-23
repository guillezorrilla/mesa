import type { CompanyPart } from '@mesa/core';
import { useState } from 'react';
import { ChoiceCards } from '@/components/ChoiceCards';
import { Muted } from '@/components/Muted';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { usePlatform } from '@/lib/MesaRoot';
import { Caution } from '../Caution';
import { GuideField } from '../GuideField';
import { GuideStep } from '../GuideStep';
import type { CompanyGuide, Wrong } from '../useCompanyGuide';

const PLACES = [
  ['folder', 'A shared folder'],
  ['splunk', 'Splunk (untested)'],
  ['datadog', 'Datadog (untested)'],
  ['s3', 'Our own storage (untested)'],
  ['https', 'Another address (untested)'],
] as const;
type Kind = (typeof PLACES)[number][0];
const ADDRESS: Partial<Record<Kind, string>> = {
  splunk: 'https://splunk.larkfield.com:8088',
  datadog: 'https://http-intake.logs.datadoghq.com',
  https: 'https://records.larkfield.com/mesa',
};
const WORK = [
  ['work', 'A profile called work', 'Nothing personal is sent. Mesa makes it on each Mac.'],
  ['default', "Everything in people's first profile", 'Also what they did there before today.'],
] as const;

type Sink = { kind?: string; dir?: string; url?: string } & Partial<
  Record<'endpoint' | 'bucket' | 'region' | 'prefix', string>
>;

const kindOf = (sink: Sink | undefined): Kind =>
  !sink || sink.dir ? 'folder' : ((sink.kind ?? 'https') as Kind);

/** Where the record of people's work goes, and which work is in it. */
export function RecordStep({ guide, part }: { guide: CompanyGuide; part: CompanyPart }) {
  const sink = part.answers['audit.sink'] as Sink | undefined;
  const profiles = part.answers['audit.profiles'] as string[] | undefined;
  const [kind, setKind] = useState(kindOf(sink));
  const [to, setTo] = useState<Sink>(sink ?? {});
  const [key, setKey] = useState(['', '']);
  const [work, setWork] = useState<'work' | 'default'>(
    profiles?.includes('default') ? 'default' : 'work',
  );
  const { wrong } = guide;
  const answered: Sink =
    kind === 'folder'
      ? { dir: to.dir ?? '' }
      : kind === 's3'
        ? {
            kind,
            endpoint: to.endpoint?.trim() ?? '',
            bucket: to.bucket?.trim() ?? '',
            region: to.region?.trim() ?? '',
            prefix: to.prefix ?? 'mesa-record/',
          }
        : { kind, url: to.url?.trim() ?? '' };
  const text = (
    name: 'url' | 'endpoint' | 'bucket' | 'region',
    label: string,
    placeholder?: string,
  ) => (
    <GuideField
      field={`audit.sink.${name}`}
      label={label}
      placeholder={placeholder}
      value={to[name] ?? ''}
      onValue={(value) => setTo({ ...to, [name]: value })}
      wrong={wrong}
    />
  );
  const secret = (at: 0 | 1, label: string) => (
    <GuideField
      field={`record-key-${at}`}
      label={label}
      type="password"
      value={key[at]}
      onValue={(value) => setKey(at === 0 ? [value, key[1] ?? ''] : [key[0] ?? '', value])}
      wrong={wrong}
    />
  );
  return (
    <GuideStep
      guide={guide}
      title="Where should the record go?"
      given={[answered, work, key]}
      fields={(kind === 'folder'
        ? ['dir']
        : kind === 's3'
          ? ['bucket', 'region', 'endpoint']
          : ['url']
      ).map((name) => `audit.sink.${name}`)}
      trying="Sending one test line..."
      disabled={kind === 's3' && !(answered.endpoint && answered.bucket && answered.region)}
      onSubmit={() =>
        void guide.answer(
          'record',
          { 'audit.sink': answered, 'audit.profiles': [work] },
          { key: kind === 's3' ? key.join('\n') : key[0] },
        )
      }
    >
      <div className="grid gap-2">
        <Label htmlFor="company-record-kind">Place</Label>
        <NativeSelect
          id="company-record-kind"
          value={kind}
          onChange={(event) => {
            setKind(event.target.value as Kind);
            setKey(['', '']);
          }}
        >
          {PLACES.map(([id, label]) => (
            <NativeSelectOption key={id} value={id}>
              {label}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </div>
      {kind === 'folder' ? (
        <FolderRow dir={to.dir} wrong={wrong} onDir={(dir) => setTo({ ...to, dir })} />
      ) : (
        <>
          {kind === 's3' ? (
            <div className="grid grid-cols-2 gap-4">
              {text('bucket', 'Bucket', 'larkfield-record')}
              {text('region', 'Region', 'eu-west-1')}
              {text('endpoint', 'Endpoint', 'https://s3.eu-west-1.amazonaws.com')}
              <span />
              {secret(0, 'Access key')}
              {secret(1, 'Secret key')}
            </div>
          ) : (
            <>
              {text('url', 'Address', ADDRESS[kind])}
              {secret(0, kind === 'datadog' ? 'API key' : 'Token')}
            </>
          )}
          <Caution>
            {kind === 'splunk' || kind === 'https' ? 'The token' : 'The key'} is only for this test.
            Each person adds one on their own Mac, once.
          </Caution>
        </>
      )}
      <div className="grid gap-2">
        <p className="font-medium text-sm">Which work is recorded?</p>
        <ChoiceCards label="Work" value={work} choices={WORK} onChange={setWork} />
      </div>
      {work === 'default' && (
        <Caution>
          The first profile also has people's personal work. All of it is sent, from before today
          too, and Mesa tells each person so.
        </Caution>
      )}
      <Muted size="xs">
        Mesa sends it once an hour, also when its window is closed. It never holds what people and
        agents say to each other.
      </Muted>
    </GuideStep>
  );
}

/** The folder by its name, and what giving access to it means. */
function FolderRow(props: {
  dir?: string;
  wrong: Wrong | undefined;
  onDir: (dir: string) => void;
}) {
  const { pickFolder } = usePlatform();
  const { dir, wrong } = props;
  const mine = wrong?.field === 'audit.sink.dir' ? wrong.message : undefined;
  return (
    <>
      <div className="grid gap-2">
        <div className="flex items-center justify-between gap-3 rounded-lg border px-4 py-3 text-sm">
          <span title={dir} className="truncate">
            {dir ? dir.split('/').filter(Boolean).at(-1) : 'No folder yet.'}
          </span>
          <Button
            type="button"
            size="sm"
            variant="outline"
            data-testid="record-folder"
            onClick={() => void pickFolder().then((picked) => picked && props.onDir(picked))}
          >
            Choose...
          </Button>
        </div>
        {mine && (
          <p role="alert" className="text-destructive text-xs">
            {mine}
          </p>
        )}
      </div>
      <Caution>
        Whoever can open the folder can read, change or delete the record, so give access to the
        right people only.
      </Caution>
    </>
  );
}
