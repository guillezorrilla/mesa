import type { Bot } from '@mesa/core';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { Muted } from '@/components/text/Muted';
import { modeLabels } from './advisors';

type Mode = NonNullable<Bot['advisorMode']>;
const MODES = [
  ['questions', modeLabels.questions, 'Sessions work on their own and ask it when they are stuck.'],
  ['plans', modeLabels.plans, 'Also checks each plan before the work starts.'],
  ['lead', modeLabels.lead, 'Also gives work to workers, follows it and settles conflicts.'],
] as const;

/** How far an advisor goes, each mode with what it means. */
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
      <ChoiceCards<Mode> label="Advisor mode" value={mode} choices={MODES} onChange={onChange} />
      {mode !== 'questions' && (
        <Muted size="xs">
          Claude Code waits for plan approval before editing. Other agents are asked to wait.
        </Muted>
      )}
    </section>
  );
}
