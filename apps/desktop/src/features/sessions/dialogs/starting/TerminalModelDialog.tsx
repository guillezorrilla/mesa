import type { Agent } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ModelField } from '@/features/models/ModelField';

export function TerminalModelDialog(props: {
  agent: Agent;
  disabled: boolean;
  onRestart: (model: string) => void;
  onCancel: () => void;
}) {
  const [model, setModel] = useState('');
  return (
    <ActionDialog
      testId="terminal-model-dialog"
      title="Change Terminal model?"
      description="Restart the agent in this conversation with the new model's default effort. Unsent text in the terminal will be lost."
      submit={{
        label: props.disabled ? 'Restarting...' : 'Restart agent',
        testId: 'restart-model',
        disabled: props.disabled || !model,
        variant: 'destructive',
      }}
      onSubmit={() => props.onRestart(model)}
      onCancel={props.onCancel}
    >
      <ModelField
        label="Model"
        value={{ agent: props.agent, model }}
        onChange={(next) => setModel(next.model)}
        disabled={props.disabled}
      />
    </ActionDialog>
  );
}
