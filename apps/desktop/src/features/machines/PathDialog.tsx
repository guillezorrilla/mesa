import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { usePlace } from '@/lib/place/usePlace';

/** A path on the machine asked for in place of the Mac's own picker; null is a cancel. */
export type AskedPath = { kind: 'folder' | 'file'; answer: (path: string | null) => void };

/** Asks where on the machine: the Mac's picker sees only the Mac. */
export function PathDialog({ asked, onDone }: { asked: AskedPath; onDone: () => void }) {
  const { machine } = usePlace();
  const [path, setPath] = useState('');
  const whole = path.trim();
  const end = (answer: string | null) => {
    asked.answer(answer);
    onDone();
  };
  return (
    <ActionDialog
      testId="path-dialog"
      title={`Which ${asked.kind} on ${machine}?`}
      description={`Give its whole path there, from the first /.`}
      submit={{
        label: `Use this ${asked.kind}`,
        testId: 'use-path',
        disabled: !whole.startsWith('/'),
      }}
      onSubmit={() => end(whole)}
      onCancel={() => end(null)}
    >
      <div className="space-y-1.5">
        <Label htmlFor="machine-path">Path</Label>
        <Input
          id="machine-path"
          autoFocus
          autoComplete="off"
          spellCheck={false}
          className="font-mono"
          placeholder={asked.kind === 'folder' ? '/home/me/code/project' : '/home/me/notes.md'}
          value={path}
          onChange={(event) => setPath(event.target.value)}
        />
      </div>
    </ActionDialog>
  );
}
