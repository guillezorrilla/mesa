import type { ProjectRow } from '@mesa/core';
import { FileDiff, Folder } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Input } from '@/components/ui/input';
import { CloneProjectDialog } from '@/features/projects/add/CloneProjectDialog';
import { SHARED_NOTE, SharedContents } from './SharedContents';
import { SharedNotice } from './SharedNotice';
import { useSharedSummary } from './useSharedSummary';

/**
 * Another person's session, opened from its link (`mesa open --from-share`): the link pasted, or from
 * a `mesa://` link, whose text is not shown; then what it holds and where it continues. A link comes
 * from anywhere, so nothing starts before the person presses Continue, and then nothing is sent: the
 * new session has the share as its context and waits for them.
 */
export function SharedSessionDialog(props: {
  /** Empty to paste one. */
  link: string;
  projects: ProjectRow[] | undefined;
  /** The projects changed: one was cloned from here. */
  onCloned: () => Promise<void>;
  onOpened: (id: string) => void;
  onCancel: () => void;
}) {
  const [link, setLink] = useState(props.link);
  const [pasted, setPasted] = useState('');
  const [getting, setGetting] = useState<string>();
  const { whole, shared, error, asks, host, agree, again } = useSharedSummary(link);

  if (getting)
    return (
      <CloneProjectDialog
        url={getting}
        onCancel={() => setGetting(undefined)}
        onCloned={async () => {
          await props.onCloned();
          again();
        }}
      />
    );
  if (!link)
    return (
      <ActionDialog
        testId="shared-session-dialog"
        title="Open a shared session"
        description="Paste the link you were sent. You will see what it is first."
        size="medium"
        submit={{ label: 'Open', testId: 'shared-link-open', disabled: !pasted.trim() }}
        onSubmit={() => setLink(pasted.trim())}
        onCancel={props.onCancel}
      >
        <Input
          autoFocus
          id="shared-link"
          data-testid="shared-link"
          aria-label="Share link"
          placeholder="https://mesaai.dev/s/..."
          autoComplete="off"
          spellCheck={false}
          value={pasted}
          onChange={(event) => setPasted(event.target.value)}
        />
      </ActionDialog>
    );
  if (!whole || error)
    return (
      <SharedNotice
        error={error}
        onPaste={() => {
          setPasted('');
          setLink('');
        }}
        onAgain={again}
        onClose={props.onCancel}
      />
    );
  if (shared)
    return (
      <SharedContents
        shared={shared}
        link={link}
        host={host}
        projects={props.projects}
        onGet={setGetting}
        onOpened={props.onOpened}
        onCancel={props.onCancel}
      />
    );
  if (asks)
    return (
      <ActionDialog
        testId="shared-session-dialog"
        title="This share is in someone's own store"
        description="It is not in Mesa's store. Mesa has asked nothing there yet: that store would see this Mac's network address. Read it only if you know whose it is."
        size="medium"
        note={SHARED_NOTE}
        submit={{ label: 'Read it from there', testId: 'shared-host-agree', disabled: false }}
        onSubmit={agree}
        onCancel={props.onCancel}
      >
        <p
          data-testid="shared-host"
          className="break-all rounded-lg border bg-card px-3 py-2.5 font-mono text-xs"
        >
          {asks}
        </p>
      </ActionDialog>
    );
  return (
    <ActionDialog
      testId="shared-session-dialog"
      title="Opening the shared session..."
      description={<Bar className="block h-3 w-3/5" />}
      size="medium"
      note={SHARED_NOTE}
      submit={{ label: 'Continue', testId: 'shared-session-start', disabled: true }}
      onSubmit={() => {}}
      onCancel={props.onCancel}
    >
      <ul aria-hidden data-testid="shared-reading" className="divide-y rounded-lg border bg-card">
        {[FileDiff, Folder].map((Icon, row) => (
          <li key={row === 0 ? 'files' : 'project'} className="flex gap-3 px-3 py-3.5">
            <Icon className="size-4 shrink-0 text-muted-foreground" />
            <span className="grid flex-1 gap-2">
              <Bar className="h-3 w-1/2" />
              <Bar className="h-2.5 w-3/4" />
            </span>
          </li>
        ))}
      </ul>
    </ActionDialog>
  );
}

const Bar = ({ className }: { className: string }) => (
  <span className={`animate-pulse rounded bg-foreground/10 ${className}`} />
);
