import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useStashes } from './useStashes';

/** Saved changes in the selected project's Git repository. */
export function GitStashes(props: { project: string; checkout?: string; onChanged: () => void }) {
  const { stashes, message, setMessage, dropping, setDropping, acting, create, change } =
    useStashes({ project: props.project, checkout: props.checkout }, props.onChanged);
  return (
    <section aria-label="Git stashes" className="space-y-3 rounded-lg border p-3">
      <h3 className="text-sm font-semibold">Stashes</h3>
      <form
        className="flex flex-wrap gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          void create();
        }}
      >
        <Input
          aria-label="Stash message"
          className="min-w-40 flex-1"
          value={message}
          onChange={(event) => setMessage(event.target.value)}
          placeholder="Optional message"
        />
        <Button type="submit" disabled={acting}>
          Stash changes
        </Button>
      </form>
      {stashes.data?.stashes.length === 0 && <Muted>No saved stashes.</Muted>}
      <ul className="divide-y">
        {stashes.data?.stashes.map((stash) => (
          <li key={stash.oid} className="flex flex-wrap items-center gap-2 py-2 text-sm">
            <span className="min-w-0 flex-1 break-all">
              <span className="font-mono">{stash.ref}</span> {stash.message}
            </span>
            <Button
              size="sm"
              variant="outline"
              disabled={acting}
              onClick={() => void change('Apply', stash)}
            >
              Apply
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={acting}
              onClick={() => void change('Pop', stash)}
            >
              Pop
            </Button>
            <Button size="sm" variant="ghost" disabled={acting} onClick={() => setDropping(stash)}>
              Drop
            </Button>
          </li>
        ))}
      </ul>
      {dropping && (
        <ActionDialog
          testId="git-drop-stash-dialog"
          title={`Drop ${dropping.ref}?`}
          description="This permanently removes the saved stash."
          submit={{
            label: 'Drop stash',
            testId: 'confirm-git-drop-stash',
            disabled: acting,
            variant: 'destructive',
          }}
          onSubmit={() => void change('Drop', dropping)}
          onCancel={() => setDropping(undefined)}
        >
          <p className="text-sm">
            <span className="font-mono">{dropping.ref}</span> {dropping.message}
          </p>
        </ActionDialog>
      )}
    </section>
  );
}
