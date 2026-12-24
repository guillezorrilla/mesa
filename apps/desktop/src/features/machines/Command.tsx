import { CopyField } from '@/components/controls/CopyField';

/** A command, whole when it is long. */
export const Command = ({ value }: { value: string }) => (
  <CopyField multiline={value.length > 60 || value.includes('\n')} value={value} />
);
