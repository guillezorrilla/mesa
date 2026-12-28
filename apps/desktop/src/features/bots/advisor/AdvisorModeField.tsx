import type { Bot } from '@mesa/core';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Muted } from '@/components/text/Muted';
import { modeLabels } from './advisors';

type Mode = NonNullable<Bot['advisorMode']>;
export function AdvisorModeField({
  mode,
  onChange,
}: {
  mode: Mode;
  onChange: (mode: Mode) => void;
}) {
  return (
    <section className="space-y-2">
      <h3 className="font-semibold text-sm">Advisor mode</h3>
      <SegmentedControl
        wide
        label="Advisor mode"
        options={[
          ['questions', modeLabels.questions],
          ['plans', modeLabels.plans],
          ['lead', modeLabels.lead],
        ]}
        value={mode}
        onChange={onChange}
      />
      <Muted size="xs">
        {mode === 'questions'
          ? 'Sessions work independently and ask for a final decision when stuck.'
          : mode === 'plans'
            ? 'Answers questions and checks plans before work starts.'
            : 'Checks plans, assigns work to workers, tracks reports and resolves conflicts.'}
      </Muted>
      {mode !== 'questions' && (
        <Muted size="xs">
          Claude Code waits for plan approval before editing. Other agents are asked to wait.
        </Muted>
      )}
    </section>
  );
}
