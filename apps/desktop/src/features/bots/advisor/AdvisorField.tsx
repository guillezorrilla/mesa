import type { AdvisorCheck, Bot } from '@mesa/core';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { botLabel } from '../botName';

/** The bots that can advise another bot or a session (CONTEXT.md, Advisor), by name. */
export const advisorsOf = (bots: readonly Bot[] | undefined) =>
  (bots ?? []).filter(({ advisorLines }) => advisorLines).map(({ name }) => name);

/** What `checks` is in words, as the CLI takes it: none for both. */
export const checksWord = (checks: readonly AdvisorCheck[] | undefined) =>
  (checks?.length === 1 && checks[0]) || '';

/** Picks an advisor and, once one is picked, what it checks. Questions it always takes. */
export function AdvisorField(props: {
  id: string;
  advisors: readonly string[];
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
  const names = other || advisors.includes(value) ? advisors : [value, ...advisors];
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
      {!other && (
        <div className="w-48">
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
