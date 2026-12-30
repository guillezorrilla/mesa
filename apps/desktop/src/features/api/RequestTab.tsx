import type { ApiRequest } from '@mesa/core/browser';
import { X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { methodColor } from './editor/methodColor';

// The CLI omits empty lists and default runner settings when it saves a request.
function definition({
  params = [],
  checks = [],
  requiresScript = false,
  runnerHooks = {},
  ...request
}: ApiRequest) {
  const {
    input = null,
    output = null,
    waitMs = 0,
    showStatus = false,
    blocked = null,
  } = runnerHooks;
  return JSON.stringify([
    request,
    params,
    checks,
    requiresScript,
    input,
    output,
    waitMs,
    showStatus,
    blocked,
  ]);
}

export function RequestTab({
  request,
  saved,
  active,
  open,
  close,
}: {
  request: ApiRequest;
  saved?: ApiRequest;
  active: boolean;
  open: () => void;
  close: () => void;
}) {
  const [confirming, setConfirming] = useState(false);
  const dirty = !saved || (request !== saved && definition(request) !== definition(saved));
  const name = request.name || 'Untitled request';
  return (
    <div
      aria-current={active}
      className="flex min-w-32 items-center rounded-md aria-current:bg-picked"
    >
      <Button
        variant="ghost"
        className="min-w-0 shrink px-2 pr-1"
        title={dirty ? `${name} (unsaved changes)` : name}
        aria-description={dirty ? 'Unsaved changes' : undefined}
        size="sm"
        onClick={open}
      >
        <span className={`font-mono text-[11px] font-semibold ${methodColor(request.method)}`}>
          {request.client?.kind ?? request.method}
        </span>
        <span className="max-w-40 truncate font-normal text-[13px]">{name}</span>
      </Button>
      <IconButton
        icon={X}
        size="icon-xs"
        label={`Close ${name}`}
        aria-description={dirty ? 'Unsaved changes' : undefined}
        className={
          dirty
            ? 'relative after:absolute after:size-2 after:rounded-full after:bg-state-waiting hover:after:hidden focus-visible:after:hidden [&:not(:hover,:focus-visible)>svg]:invisible'
            : undefined
        }
        onClick={() => (dirty ? setConfirming(true) : close())}
      />
      {confirming && (
        <ActionDialog
          testId="api-close-unsaved"
          title={`Close “${name}” with unsaved changes?`}
          description="Your edits will stay in the collection until you reload or quit. Use Save all to keep them."
          onCancel={() => setConfirming(false)}
          onSubmit={close}
          submit={{ label: 'Close tab', testId: 'api-confirm-close-tab', disabled: false }}
        />
      )}
    </div>
  );
}
