import { repositoryUrl } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { warningOf } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';

/** Native project links keep their explicit checkout confirmation without a Projects overview. */
export function CloneProjectDialog(props: {
  url: string;
  onCancel: () => void;
  onCloned: (name: string) => Promise<void>;
}) {
  const [url, setUrl] = useState(props.url);
  /** The address that could not be cloned. */
  const [failed, setFailed] = useState<string>();
  const { machine, code } = usePlace();
  const run = useRun();
  const { acting, act } = useAct();
  let valid = false;
  try {
    repositoryUrl(url);
    valid = true;
  } catch {
    /* Core validates again before git runs. */
  }
  return (
    <ActionDialog
      testId="clone-project-dialog"
      title="Clone project"
      description="Clone this repository locally and add it to the sidebar."
      submit={{ label: 'Clone and register', testId: 'clone-project', disabled: !valid || acting }}
      onCancel={() => !acting && props.onCancel()}
      onSubmit={() => {
        if (!valid || acting) return;
        void act(async () => {
          const cloned = await run('projects.clone', { url: url.trim() });
          if (!cloned) {
            setFailed(url.trim());
            return undefined;
          }
          await props.onCloned(cloned.name);
          props.onCancel();
          return warningOf(cloned);
        });
      }}
    >
      <Input
        data-testid="repository-url"
        aria-label="Repository URL or Mesa project link"
        value={url}
        disabled={acting}
        onInput={(event) => setUrl(event.currentTarget.value)}
      />
      {machine && failed && (
        <p className="text-sm">
          A private project needs {machine}'s own sign-in.{' '}
          <Button
            type="button"
            variant="link"
            className="h-auto p-0"
            onClick={() => {
              props.onCancel();
              code(machine, failed);
            }}
          >
            Connect your code
          </Button>
        </p>
      )}
    </ActionDialog>
  );
}
