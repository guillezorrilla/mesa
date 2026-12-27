import { CloudProjectDialog } from '../session/CloudProjectDialog';
import { ProdAskDialog } from './ProdAskDialog';
import type { useLogAsk } from './useLogAsk';

export function AskDialogs({ ask }: { ask: ReturnType<typeof useLogAsk> }) {
  return (
    <>
      {ask.picking && (
        <CloudProjectDialog
          title="Read code from which project?"
          description={`${ask.name} reads this project's code, read-only, to follow the stacks of ${ask.picking.join(', ')}. Asked once: Fix in session uses it too.`}
          submit="Ask"
          onPick={(project) => void ask.pick(project)}
          onCancel={ask.cancelPick}
        />
      )}
      {ask.confirming && (
        <ProdAskDialog
          projects={ask.confirming}
          label={`Send and ask ${ask.name}`}
          onConfirm={() => void ask.confirm()}
          onCancel={ask.cancel}
        />
      )}
    </>
  );
}
