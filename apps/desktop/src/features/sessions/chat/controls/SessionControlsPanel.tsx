import type { ManagedRow } from '@mesa/core';
import { type ComponentProps, useRef, useState } from 'react';
import { FreshFor } from '@/lib/calls/useCommand';
import { ContextRing } from '../../selected/details/ContextRing';
import { ChatComposer } from '../composer/ChatComposer';
import { ComposerFooter } from '../composer/ComposerFooter';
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
  composer?: ComponentProps<typeof ChatComposer>;
  workspace?: ComponentProps<typeof ComposerFooter>['workspace'];
}) {
  const { workspace, composer } = props;
  const context = useRef<HTMLButtonElement>(null);
  const usage = useRef<HTMLButtonElement>(null);
  const [modelOpen, setModelOpen] = useState(false);
  const { controls, pending, failure, apply, checkUsage } = useSessionControls(
    props.row,
    composer?.chat?.messages.length,
  );
  const onCommand = (prompt: string) => {
    const button =
      prompt.trim() === '/context' && props.row.agent !== 'claude'
        ? context.current
        : prompt.trim() === '/usage'
          ? usage.current
          : null;
    if (button) {
      button.click();
      return true;
    }
    if (!controls || prompt.trim() !== '/model') return false;
    setModelOpen(true);
    return true;
  };
  const onReturnFocus = () => composer?.fieldRef?.current?.focus();
  const tools = controls && (
    <>
      <ContextRing ref={context} context={props.row.context} showPercent />
      {controls.modes.length > 0 && (
        <ModePicker
          controls={controls}
          busy={pending?.mode !== undefined}
          onPick={(mode) => void apply({ mode })}
          onReturnFocus={onReturnFocus}
        />
      )}
    </>
  );
  return (
    <>
      {composer ? <ChatComposer {...composer} tools={tools} onCommand={onCommand} /> : tools}
      <ComposerFooter workspace={workspace}>
        {controls && (
          <div data-testid="session-controls" className="contents">
            <UsagePopover ref={usage} controls={controls} onCheck={checkUsage} />
            {failure && (
              <p role="alert" className="mr-auto truncate text-destructive text-xs" title={failure}>
                {failure}
              </p>
            )}
            {/* The list of models is the same in every chat: one read serves them for a while. */}
            <FreshFor value={MODELS_FRESH_MS}>
              <ModelPicker
                last={
                  props.row.agent === 'claude' && props.row.context?.model
                    ? {
                        model: props.row.context.model,
                        effort: props.row.effort ? undefined : props.row.context.effort,
                      }
                    : undefined
                }
                controls={controls}
                busy={pending !== undefined && pending.mode === undefined}
                open={modelOpen}
                onOpenChange={setModelOpen}
                onPick={(change) => void apply(change)}
                onReturnFocus={onReturnFocus}
              />
            </FreshFor>
          </div>
        )}
      </ComposerFooter>
    </>
  );
}
