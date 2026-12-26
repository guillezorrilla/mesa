import { Sparkles } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { PullRequestTextDialog } from './PullRequestTextDialog';
import { useSync } from './useSync';

/** What one selected checkout's branch sends to its remote: push, pull, and the pull request's text. */
export function GitSyncPanel(props: { project: string; checkout?: string; onChanged: () => void }) {
  const [pending, setPending] = useState<'push' | 'pull'>();
  const [writing, setWriting] = useState(false);
  const tracking = useCommand('git.tracking', { project: props.project, checkout: props.checkout });
  const target = tracking.data;
  const { acting, sync } = useSync({ project: props.project, checkout: props.checkout }, () => {
    setPending(undefined);
    props.onChanged();
  });
  return (
    <section aria-label="Git sync" className="space-y-3 rounded-lg border p-3">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-semibold">Remote</h3>
        <Button size="sm" variant="ghost" onClick={() => setWriting(true)}>
          <Sparkles aria-hidden /> Write PR text
        </Button>
      </div>
      {target ? (
        <>
          <p className="text-sm">
            <span className="font-mono">{target.branch}</span> tracks{' '}
            <span className="font-mono">
              {target.remote}/{target.upstream}
            </span>
          </p>
          <div className="flex gap-2">
            <Button
              size="sm"
              variant="outline"
              disabled={acting}
              onClick={() => setPending('pull')}
            >
              Pull fast-forward
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={acting}
              onClick={() => setPending('push')}
            >
              Push
            </Button>
          </div>
        </>
      ) : (
        <Muted>
          {tracking.busy
            ? 'Loading upstream...'
            : "Set this branch's upstream in Git to use push or pull."}
        </Muted>
      )}
      {pending && target && (
        <ActionDialog
          testId="git-sync-dialog"
          title={`${pending === 'push' ? 'Push' : 'Pull'} ${target.branch}?`}
          description={
            pending === 'push'
              ? `Push HEAD to ${target.remote}/${target.upstream} without force.`
              : `Pull ${target.remote}/${target.upstream} by fast-forward only. The checkout must be clean.`
          }
          submit={{
            label: pending === 'push' ? 'Push' : 'Pull',
            testId: 'confirm-git-sync',
            disabled: acting,
          }}
          onSubmit={() => void sync(pending)}
          onCancel={() => setPending(undefined)}
        >
          <p className="font-mono text-sm break-all">{target.checkout.path}</p>
        </ActionDialog>
      )}
      {writing && (
        <PullRequestTextDialog
          project={props.project}
          checkout={props.checkout}
          onClose={() => setWriting(false)}
        />
      )}
    </section>
  );
}
