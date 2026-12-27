import type { ManagedRow } from '@mesa/core';
import { Folder, GitBranch, type LucideIcon } from 'lucide-react';
import { type ComponentProps, useState } from 'react';
import { Button } from '@/components/ui/button';
import { FreshFor } from '@/lib/calls/useCommand';
import { ContextRing } from '../../selected/details/ContextRing';
import { ChatComposer } from '../composer/ChatComposer';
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
  workspace?: { project: string; branch?: string; open: (panel: 'files' | 'git') => void };
}) {
  const { workspace, composer } = props;
  const [modelOpen, setModelOpen] = useState(false);
  const { controls, pending, failure, apply, checkUsage } = useSessionControls(
    props.row,
    composer?.chat?.messages.length,
  );
  const onCommand = (prompt: string) => {
    if (prompt.trim() !== '/model') return false;
    setModelOpen(true);
    return true;
  };
  const onReturnFocus = () => composer?.fieldRef?.current?.focus();
  const tools = controls && (
    <>
      <ContextRing context={props.row.context} showPercent />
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
      {controls && (
        <div
          data-testid="session-controls"
          className="flex min-w-0 flex-wrap items-center justify-end gap-x-1 px-1 text-muted-foreground"
        >
          {workspace && (
            <div className="mr-auto flex min-w-0 max-w-full items-center gap-1">
              <WorkspaceLink
                icon={Folder}
                label="Open Files"
                text={workspace.project}
                onClick={() => workspace.open('files')}
              />
              {workspace.branch && (
                <>
                  <span className="h-4 border-l" />
                  <WorkspaceLink
                    icon={GitBranch}
                    label="Open Git"
                    text={workspace.branch}
                    onClick={() => workspace.open('git')}
                  />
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
              open={modelOpen}
              onOpenChange={setModelOpen}
              onPick={(change) => void apply(change)}
              onReturnFocus={onReturnFocus}
            />
          </FreshFor>
        </div>
      )}
    </>
  );
}

function WorkspaceLink({
  icon: Icon,
  label,
  text,
  onClick,
}: {
  icon: LucideIcon;
  label: string;
  text: string;
  onClick: () => void;
}) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="xs"
      className="min-w-0 shrink font-normal"
      title={label}
      onClick={onClick}
    >
      <Icon aria-hidden />
      <span className="truncate">{text}</span>
    </Button>
  );
}
