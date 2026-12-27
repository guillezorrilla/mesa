import type { Bot } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { botLabel } from '../botName';
import { modeLabels } from './advisors';

/** Picks an advisor and, once one is picked, what it checks. Questions it always takes. */
export function AdvisorField(props: {
  id: string;
  advisors: readonly Bot[];
  /** The advisor's name, or one of `others`. */
  value: string;
  /** `plan`, `pull-request`, or empty for both. */
  checks: string;
  /** The choices that are no bot, first in the list. */
  others: readonly (readonly [value: string, label: string])[];
  size?: 'sm';
  label?: string;
  disabled?: boolean;
  onAdvisor: (advisor: string) => void;
  onChecks: (checks: string) => void;
}) {
  const { advisors, value, others, size, disabled } = props;
  const other = others.some(([each]) => each === value);
  // One that was renamed or removed still shows, so it can be changed.
  const mode = advisors.find(({ name }) => name === value)?.advisorMode;
  const names = advisors.map(({ name }) => name);
  if (!other && !names.includes(value)) names.unshift(value);
  return (
    <div className="flex flex-wrap items-center justify-end gap-2">
      <div className="w-40">
        <NativeSelect
          id={props.id}
          aria-label={props.label}
          size={size}
          disabled={disabled}
          value={value}
          onChange={({ target }) => props.onAdvisor(target.value)}
        >
          {others.map(([each, label]) => (
            <NativeSelectOption key={each} value={each}>
              {label}
            </NativeSelectOption>
          ))}
          {names.map((name) => (
            <NativeSelectOption key={name} value={name}>
              {botLabel(name)}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </div>
      {!other && mode && <Muted size="xs">{modeLabels[mode]}</Muted>}
      {!other && !mode && (
        <div className="w-58">
          <NativeSelect
            aria-label="What the advisor checks"
            data-testid="advisor-checks"
            size={size}
            disabled={disabled}
            value={props.checks}
            onChange={({ target }) => props.onChecks(target.value)}
          >
            <NativeSelectOption value="">Plans and pull requests</NativeSelectOption>
            <NativeSelectOption value="plan">Plans</NativeSelectOption>
            <NativeSelectOption value="pull-request">Pull requests</NativeSelectOption>
          </NativeSelect>
        </div>
      )}
    </div>
  );
}
