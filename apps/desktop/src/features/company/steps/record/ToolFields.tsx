import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Caution } from '../../Caution';
import { GuideField } from '../../GuideField';
import type { Wrong } from '../../useCompanyGuide';

const TOOLS = [
  ['splunk', 'Splunk'],
  ['datadog', 'Datadog'],
  ['s3', 'Your own storage'],
  ['https', 'Another address'],
] as const;
export type Tool = (typeof TOOLS)[number][0];
const ADDRESS: Partial<Record<Tool, string>> = {
  splunk: 'https://splunk.larkfield.com:8088',
  datadog: 'https://http-intake.logs.datadoghq.com',
  https: 'https://records.larkfield.com/mesa',
};
export type Sink = { kind?: string; dir?: string; url?: string } & Partial<
  Record<'endpoint' | 'bucket' | 'region' | 'prefix', string>
>;

/** Which tool takes the record, where it is, and the key this one test needs. */
export function ToolFields(props: {
  tool: Tool;
  onTool: (tool: Tool) => void;
  to: Sink;
  onTo: (to: Sink) => void;
  keys: readonly [string, string];
  onKeys: (keys: [string, string]) => void;
  wrong: Wrong | undefined;
}) {
  const { tool, to, keys, wrong } = props;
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
      onValue={(value) => props.onTo({ ...to, [name]: value })}
      wrong={wrong}
    />
  );
  const secret = (at: 0 | 1, label: string) => (
    <GuideField
      field={`record-key-${at}`}
      label={label}
      type="password"
      value={keys[at]}
      onValue={(value) => props.onKeys(at === 0 ? [value, keys[1]] : [keys[0], value])}
      wrong={wrong}
    />
  );
  return (
    <>
      <div className="grid gap-2">
        <Label htmlFor="company-record-tool">Which one</Label>
        <NativeSelect
          id="company-record-tool"
          value={tool}
          onChange={(event) => props.onTool(event.target.value as Tool)}
        >
          {TOOLS.map(([id, label]) => (
            <NativeSelectOption key={id} value={id}>
              {label}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </div>
      {tool === 's3' ? (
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
          {text('url', 'Address', ADDRESS[tool])}
          {secret(0, tool === 'datadog' ? 'API key' : 'Token')}
        </>
      )}
      <Caution>
        What you type here is only for this test. Each person adds a key on their own Mac, once.
      </Caution>
    </>
  );
}
