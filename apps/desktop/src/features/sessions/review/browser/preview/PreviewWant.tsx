import { FolderLock, Link2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type { PreviewWants } from '@/lib/bridge/platform';

/** Over the page of a preview: what it asks for that is not its own, for the person to decide. */
export function PreviewWant(props: { wants: PreviewWants; onYes: () => void; onNo: () => void }) {
  const { kind, value } = props.wants;
  const folder = kind === 'folder';
  const Icon = folder ? FolderLock : Link2;
  return (
    <div
      role="alert"
      className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b bg-state-waiting/10 px-3 py-2 text-xs"
    >
      <Icon aria-hidden className="size-4 shrink-0 text-state-waiting" />
      <p className="min-w-48 flex-1 break-words">
        {folder ? 'This page asks for files outside its folder, in ' : 'This page wants to open '}
        <span className="break-all font-mono">{value || 'the top folder'}</span>
      </p>
      <span className="flex gap-1.5">
        <Button size="xs" variant="outline" onClick={props.onNo}>
          {folder ? 'Do not allow' : 'Cancel'}
        </Button>
        <Button size="xs" onClick={props.onYes}>
          {folder ? 'Allow this folder' : 'Open'}
        </Button>
      </span>
    </div>
  );
}
