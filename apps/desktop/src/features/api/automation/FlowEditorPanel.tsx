import type { ApiFlow, ApiMonitorSettings } from '@mesa/core/browser';
import { GitFork } from 'lucide-react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import type { StepDraft } from './draft';
import { StepRows } from './StepRows';

export function FlowEditorPanel({
  route,
  flow,
  edit,
  steps,
  editSteps,
  disabled,
}: {
  route: ApiMonitorSettings['route'];
  flow: ApiFlow;
  edit: (flow: ApiFlow) => void;
  steps: StepDraft[];
  editSteps: (steps: StepDraft[]) => void;
  disabled: boolean;
}) {
  return (
    <div className="grid gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <strong className="font-medium">GET {route}</strong>
        <span className="text-muted-foreground">Mock serves {flow.endpoint}</span>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span>Map to a boolean</span>
        <SegmentedControl
          label="Map to a boolean"
          value={flow.map}
          disabled={disabled}
          options={[
            ['ok', 'Response /ok'],
            ['retried', 'Needed a retry'],
          ]}
          onChange={(map) => edit({ ...flow, map })}
        />
      </div>
      <div className="grid grid-cols-2 gap-3 border-t pt-3">
        {(['onTrue', 'onFalse'] as const).map((key) => (
          <Label key={key} className="grid gap-2">
            <span className="flex items-center gap-2">
              <GitFork className="size-4" />
              {key === 'onTrue' ? 'If true' : 'If false'}
            </span>
            <NativeSelect
              aria-label={key === 'onTrue' ? 'If true' : 'If false'}
              disabled={disabled}
              value={flow[key]}
              onChange={(event) => edit({ ...flow, [key]: event.target.value })}
            >
              <option value="pass">Pass</option>
              <option value="fail">Fail</option>
              <option value="verify">POST /verify</option>
              <option value="steps">Calls below</option>
            </NativeSelect>
          </Label>
        ))}
      </div>
      <p className="text-muted-foreground text-xs">
        The verification mock receives the mapped value as ok. Only true passes. Unmatched or
        missing responses always fail.
      </p>
      <StepRows steps={steps} edit={editSteps} disabled={disabled} />
    </div>
  );
}
