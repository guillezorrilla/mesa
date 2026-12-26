import type { ManagedRow } from '@mesa/core';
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
  modelOpen?: boolean;
  onModelOpenChange?: (open: boolean) => void;
  onReturnFocus?: () => void;
}) {
  const { controls, pending, failure, apply, checkUsage } = useSessionControls(
    props.row,
    props.items,
  );
  if (!controls) return null;
  return (
    <div
      data-testid="session-controls"
      className="flex flex-wrap items-center justify-end gap-1 px-1"
    >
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
      {controls.modes.length > 0 && (
        <ModePicker
          controls={controls}
          busy={pending?.mode !== undefined}
          onPick={(mode) => void apply({ mode })}
          onReturnFocus={props.onReturnFocus}
        />
      )}
      <span className="px-1">
        <ContextRing context={props.row.context} />
      </span>
      <UsagePopover controls={controls} onCheck={checkUsage} />
    </div>
  );
}
