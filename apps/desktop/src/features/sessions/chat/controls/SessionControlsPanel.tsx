import type { ManagedRow } from '@mesa/core';
import { Folder, GitBranch } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { FreshFor } from '@/lib/calls/useCommand';
import { ContextRing } from '../../selected/details/ContextRing';
import { ModelPicker } from './ModelPicker';
import { ModePicker } from './ModePicker';
import { UsagePopover } from './UsagePopover';
import { useSessionControls } from './useSessionControls';

const MODELS_FRESH_MS = 30 * 60_000;

/**
 * A Structured session's controls under Chat's composer (ADR-0029): model and effort, mode,
 * context and usage. Model and mode pick from menus as Claude Desktop's (#1222); a pick shows at
 * once with a spinner on its trigger, then the agent's confirmed value; a refusal rolls it back
 * and shows beside them. `modelOpen` lets `/model` open the model menu from the composer, and
 * closing a menu gives the keys back to it (`onReturnFocus`).
 */
export function SessionControlsPanel(props: {
  row: ManagedRow;
  items?: number;
  children?: (tools?: ReactNode) => ReactNode;
  workspace?: { project: string; branch?: string; open: (panel: 'files' | 'git') => void };
  modelOpen?: boolean;
  onModelOpenChange?: (open: boolean) => void;
  onReturnFocus?: () => void;
}) {
  const { controls, pending, failure, apply, checkUsage } = useSessionControls(
    props.row,
    props.items,
  );
  const { workspace, children } = props;
  const tools = controls && (
    <>
      <ContextRing context={props.row.context} showPercent />
      {controls.modes.length > 0 && (
        <ModePicker
          controls={controls}
          busy={pending?.mode !== undefined}
          onPick={(mode) => void apply({ mode })}
          onReturnFocus={props.onReturnFocus}
        />
      )}
    </>
  );
  return (
    <>
      {children ? children(tools) : tools}
      {controls && (
        <div
          data-testid="session-controls"
          className="flex min-w-0 flex-wrap items-center justify-end gap-x-1 px-1 text-muted-foreground"
        >
          {workspace && (
            <div className="mr-auto flex min-w-0 max-w-full items-center gap-1">
              <Button
                type="button"
                variant="ghost"
                size="xs"
                className="min-w-0 shrink font-normal"
                title="Open Files"
                onClick={() => workspace.open('files')}
              >
                <Folder aria-hidden />
                <span className="truncate">{workspace.project}</span>
              </Button>
              {workspace.branch && (
                <>
                  <span className="h-4 border-l" />
                  <Button
                    type="button"
                    variant="ghost"
                    size="xs"
                    className="min-w-0 shrink font-normal"
                    title="Open Git"
                    onClick={() => workspace.open('git')}
                  >
                    <GitBranch aria-hidden />
                    <span className="truncate">{workspace.branch}</span>
                  </Button>
                </>
              )}
            </div>
          )}
          <UsagePopover controls={controls} onCheck={checkUsage} />
          {failure && (
            <p role="alert" className="mr-auto truncate text-destructive text-xs" title={failure}>
              {failure}
            </p>
          )}
          {/* The list of models is the same in every chat: one read serves them for a while. */}
          <FreshFor value={MODELS_FRESH_MS}>
            <ModelPicker
              controls={controls}
              busy={pending !== undefined && pending.mode === undefined}
              open={props.modelOpen}
              onOpenChange={props.onModelOpenChange}
              onPick={(change) => void apply(change)}
              onReturnFocus={props.onReturnFocus}
            />
          </FreshFor>
        </div>
      )}
    </>
  );
}
