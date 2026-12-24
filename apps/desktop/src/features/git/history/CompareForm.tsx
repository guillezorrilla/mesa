import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

/** Two refs to compare, typed; `head` is the commit picked in the list until another is typed. */
export function CompareForm(props: {
  head: string;
  onCompare: (base: string, head: string) => void;
}) {
  const [base, setBase] = useState('');
  const [typed, setHead] = useState<string>();
  const head = typed ?? props.head;
  return (
    <form
      className="flex shrink-0 items-center gap-2 border-b px-3 py-2"
      onSubmit={(event) => {
        event.preventDefault();
        props.onCompare(base.trim(), head.trim());
      }}
    >
      <Input
        aria-label="Compare base"
        size="sm"
        className="flex-1 font-mono"
        value={base}
        onChange={(event) => setBase(event.target.value)}
        placeholder="Base branch or commit"
      />
      <Input
        aria-label="Compare head"
        size="sm"
        className="flex-1 font-mono"
        value={head}
        onChange={(event) => setHead(event.target.value)}
        placeholder="Head branch or commit"
      />
      <Button type="submit" size="sm" disabled={!base.trim() || !head.trim()}>
        Compare
      </Button>
    </form>
  );
}
