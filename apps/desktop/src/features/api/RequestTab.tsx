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
    saves = [],
    sets = [],
    skips = [],
    jumps = [],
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
    saves,
    sets,
    skips,
    jumps,
    waitMs,
    showStatus,
    blocked,
  ]);
}

export function RequestTab({
  request,
  saved,
  active,
  focusable,
  open,
  close,
}: {
  request: ApiRequest;
  saved?: ApiRequest;
  active: boolean;
  focusable: boolean;
  open: () => void;
  close: () => void;
}) {
  const [confirming, setConfirming] = useState(false);
  const dirty = !saved || (request !== saved && definition(request) !== definition(saved));
  const name = request.name || 'Untitled request';
  return (
    <div
      aria-current={active}
      className="group/tab flex min-w-24 max-w-52 items-center rounded-md text-muted-foreground hover:bg-accent/50 aria-current:bg-picked aria-current:text-foreground"
    >
      <Button
        variant="ghost"
        role="tab"
        aria-selected={active}
        tabIndex={focusable ? 0 : -1}
        className="min-w-0 flex-1 scroll-mr-6 justify-start gap-1 px-2 pr-0 hover:bg-transparent focus-visible:ring-inset"
        title={dirty ? `${name} (unsaved changes)` : name}
        aria-description={dirty ? 'Unsaved changes' : undefined}
        size="sm"
        onClick={open}
      >
        <span
          className={`max-w-[65%] shrink-0 truncate font-mono text-[11px] font-semibold ${methodColor(request.method)}`}
        >
          {request.client?.kind ?? request.method}
        </span>
        <span className="truncate font-normal text-[13px]">{name}</span>
      </Button>
      <IconButton
        icon={X}
        tabIndex={active ? 0 : -1}
        size="icon-xs"
        label={`Close ${name}`}
        aria-description={dirty ? 'Unsaved changes' : undefined}
        className={
          dirty
            ? 'relative after:absolute after:size-2 after:rounded-full after:bg-state-waiting hover:after:hidden focus-visible:after:hidden [&:not(:hover,:focus-visible)>svg]:invisible'
            : 'opacity-0 group-hover/tab:opacity-100 group-focus-within/tab:opacity-100 group-aria-current/tab:opacity-100 focus-visible:ring-inset'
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
