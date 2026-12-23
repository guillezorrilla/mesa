import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { clean, type Field } from './values';

const FIELDS: Record<Field, readonly [label: string, line: string, example: string]> = {
  name: ['Name', 'What Mesa and Terminal call it. Small letters, digits and dashes.', 'harbor-box'],
  project: [
    'Google Cloud project ID',
    'A project only for this. Its ID is on the project page.',
    'my-mesa-project',
  ],
  zone: ['Zone', 'Where it runs. Closer to you is faster.', 'us-central1-a'],
  user: [
    'User name',
    'The name you sign in with on the machine. Best one that only Mesa uses.',
    'mesa',
  ],
  ip: ['Address', "The machine's public IP address or host name.", '203.0.113.10'],
};

/** One of the person's values, which only takes what may stand in a command. */
export function ValueField(props: {
  field: Field;
  value: string;
  /** The name is another machine's. */
  taken?: boolean;
  onChange: (value: string) => void;
}) {
  const { field, taken } = props;
  const [label, line, example] = FIELDS[field];
  const id = `guide-${field}`;
  return (
    <div className="space-y-1.5">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        value={props.value}
        placeholder={example}
        aria-invalid={taken || undefined}
        aria-describedby={`${id}-line`}
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => props.onChange(clean(field, event.target.value))}
      />
      <p
        id={`${id}-line`}
        className={taken ? 'text-state-failed text-xs' : 'text-muted-foreground text-xs'}
      >
        {taken ? 'This name is in use. Choose another. To delete that machine, see below.' : line}
      </p>
    </div>
  );
}
