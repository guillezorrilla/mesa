import { useRef, useState } from 'react';
import { ChoiceCards } from '@/components/controls/ChoiceCards';
import { ErrorLine } from '@/components/status/ErrorLine';
import { NamedSteps } from '@/components/steps/NamedSteps';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import type { PageProps } from '../dialog/MachineDialog';
import { MachinePage } from '../dialog/MachinePage';
import { useAddMachine } from '../dialog/useAddMachine';
import { RulesNotice } from '../RulesNote';
import { CostBox } from './CostBox';
import { CLOUDS } from './clouds';
import type { Cloud } from './clouds/cloud';
import { type Draft, keepDraft, keptDraft } from './draft';
import { GoodToKnow } from './GoodToKnow';
import { GuideSteps } from './GuideSteps';
import { ReachCheck } from './ReachCheck';
import { ValueField } from './ValueField';
import type { Field, Values } from './values';

/** Add machine, step by step: where it runs, a few values, then each step with them filled in. */
export function GuidePage({ onView }: PageProps) {
  const { known } = usePlace();
  const [draft, setDraft] = useState(keptDraft);
  const cloud: Cloud = CLOUDS.find((each) => each.id === draft.cloud) ?? CLOUDS[0];
  const values: Values = { ...draft.values, user: cloud.user ?? draft.values.user };
  const given = cloud.fields.every((field) => values[field]);
  /** What is not kept is asked for again before the page that was left. */
  const [asking, setAsking] = useState(draft.at > 1 && !given);
  const [removing, setRemoving] = useState(false);
  const [reached, setReached] = useState(false);
  const { adding, error, add } = useAddMachine((name) => {
    keepDraft(undefined);
    onView({ view: 'setup', name });
  });
  const top = useRef<HTMLHeadingElement>(null);

  const at = asking ? 1 : draft.at;
  const keep = (change: Partial<Draft>) => {
    const next = { ...draft, ...change };
    setDraft(next);
    keepDraft(next);
  };
  const put = (field: Field) => (value: string) => {
    setReached(false);
    keep({ values: { ...draft.values, [field]: value } });
  };
  /** The new page is read from its top, by the eye and by a screen reader. */
  const fromTop = () =>
    requestAnimationFrame(() => {
      top.current?.closest('section[tabindex]')?.scrollTo(0, 0);
      top.current?.focus();
    });
  const go = (to: number) => {
    if (asking && to > at) setAsking(false);
    else {
      setAsking(false);
      keep({ at: to });
    }
    setRemoving(false);
    fromTop();
  };
  const remove = (on: boolean) => {
    setRemoving(on);
    fromTop();
  };

  const taken = Boolean(known?.machines.some((machine) => machine.name === values.name));
  const part = cloud.parts[at - 2];
  const last = at === cloud.parts.length + 1;
  const ready = at === 0 || (at === 1 ? given && !taken : !last || reached);
  const before = cloud.parts
    .slice(0, Math.max(0, at - 2))
    .reduce((sum, each) => sum + each.steps.length, 0);
  const field = (name: Field) => (
    <ValueField
      key={name}
      field={name}
      value={draft.values[name]}
      taken={name === 'name' && taken}
      onChange={put(name)}
    />
  );
  const steps = (list: Cloud['parts'][number]['steps'], from: number) => (
    <GuideSteps
      steps={list}
      from={from}
      values={values}
      ask={field('ip')}
      check={<ReachCheck name={values.name} reached={reached} onReached={() => setReached(true)} />}
    />
  );
  const heading = (text: string) => (
    <h3 ref={top} tabIndex={-1} className="font-medium text-base outline-none">
      {text}
    </h3>
  );
  return (
    <MachinePage
      title={
        at === 0
          ? 'Where will it run?'
          : cloud.id === 'own'
            ? 'Connect your machine'
            : `A machine at ${cloud.name}`
      }
      line={
        at === 0
          ? 'The machine is yours, in your own account. Mesa shows you each step.'
          : 'You can close this and go on later. Your place is kept.'
      }
      onBack={() => onView({ view: 'start' })}
      foot={
        <>
          {last && !removing && <RulesNotice company={known?.company} />}
          <ErrorLine>{error}</ErrorLine>
          <div className="flex items-center justify-between gap-2">
            {at > 0 && given && cloud.remove && !removing ? (
              <Button variant="link" className="px-0" onClick={() => remove(true)}>
                How to delete it
              </Button>
            ) : (
              <span />
            )}
            <div className="flex gap-2">
              {removing ? (
                <Button variant="outline" onClick={() => remove(false)}>
                  Back to the steps
                </Button>
              ) : (
                <>
                  {at > 0 && (
                    <Button variant="outline" onClick={() => go(at - 1)}>
                      Previous
                    </Button>
                  )}
                  {last ? (
                    <Button
                      data-testid="submit-machine"
                      disabled={!ready || adding}
                      onClick={() => void add(values.name, 'default')}
                    >
                      {adding ? 'Adding' : `Add ${values.name}`}
                    </Button>
                  ) : (
                    <Button disabled={!ready} onClick={() => go(at + 1)}>
                      Next
                    </Button>
                  )}
                </>
              )}
            </div>
          </div>
        </>
      }
    >
      {at > 0 && !removing && (
        <NamedSteps
          steps={['Details', ...cloud.parts.map((each) => each.short)]}
          current={at - 1}
        />
      )}
      {at === 0 && (
        <ChoiceCards
          label="Where it runs"
          value={draft.cloud}
          choices={CLOUDS.map(
            (each: Cloud) => [each.id as Draft['cloud'], each.name, each.line] as const,
          )}
          onChange={(id) => {
            setReached(false);
            keep({ cloud: id });
          }}
        />
      )}
      {at === 1 && (
        <>
          <div className="space-y-1">
            {heading('A few details')}
            <Muted>
              {asking && !values.ip && cloud.fields.includes('ip')
                ? 'Mesa does not keep the address. Give it again, and you go on where you were.'
                : 'Mesa puts them in every step for you. They stay on this Mac.'}
            </Muted>
          </div>
          {cloud.fields.map(field)}
          {cloud.cost && <CostBox name={cloud.name} cost={cloud.cost} />}
          <GoodToKnow disk={cloud.disk} />
        </>
      )}
      {removing && cloud.remove && (
        <section className="space-y-4">
          {heading('To delete it later')}
          {steps(cloud.remove, 0)}
        </section>
      )}
      {part && !removing && (
        <section className="space-y-4">
          {heading(part.title)}
          {steps(part.steps, before)}
        </section>
      )}
    </MachinePage>
  );
}
