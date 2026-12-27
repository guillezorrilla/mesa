import { CODEX_REVIEW_TITLE, HOOKS_UPDATE_DETAIL } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { FactList } from '@/components/lists/FactList';
import { Notice } from '@/components/status/Notice';
import { useSaidInPlace } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { hookChanges } from './hookAgents';
import { useHooksUpdateDialog } from './useHooksUpdateDialog';

export function HooksUpdateDialog(props: {
  onClose: () => void;
  onUpdated?: () => void;
  onRecheck?: () => Promise<void>;
  connected?: string;
  testId?: string;
}) {
  const { status, busy, updating, finished, current, submit, review, warning, error } =
    useHooksUpdateDialog(props.onRecheck);
  useSaidInPlace(error ?? '');
  const close = () => {
    if (busy) return;
    if (finished && current) props.onUpdated?.();
    props.onClose();
  };
  const title = props.connected ? `${props.connected} connected` : 'Update session hooks';
  const description = props.connected
    ? "One more step: update Mesa's session hooks so your agents get the advice."
    : HOOKS_UPDATE_DETAIL;
  const result = current ? 'Session hooks are up to date' : 'No hook update needed';
  const action = finished ? 'Done' : error ? 'Try again' : 'Update hooks';
  return (
    <ActionDialog
      testId={props.testId ?? 'hooks-update-dialog'}
      title={finished ? result : title}
      description={finished ? 'Mesa checked your agent settings.' : description}
      cancel="Not now"
      finished={finished || busy}
      error={error}
      submit={{
        label: busy ? (updating ? 'Updating...' : 'Checking...') : action,
        testId: 'hooks-update-submit',
        disabled: busy || (!status && !error),
      }}
      onSubmit={finished ? close : () => void submit()}
      onCancel={close}
    >
      {status && !finished && (
        <div className="grid gap-3 text-sm">
          <FactList wide facts={hookChanges(status)} />
          <Muted>
            Mesa updates its entries in your agents' settings and leaves other hooks in place.
          </Muted>
        </div>
      )}
      {review && (
        <Notice tone="warning" title={CODEX_REVIEW_TITLE}>
          {review}
        </Notice>
      )}
      {warning && <Notice tone="warning" title={warning} />}
    </ActionDialog>
  );
}
