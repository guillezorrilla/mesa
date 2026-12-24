import { useRef, useState } from 'react';
import { NamedSteps } from '@/components/steps/NamedSteps';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import type { PageProps } from '../dialog/MachineDialog';
import { MachinePage } from '../dialog/MachinePage';
import { RulesNotice } from '../RulesNote';
import { CLOUDS, type CloudId } from './clouds';
import type { Cloud } from './clouds/cloud';
import { type Draft, draftFor, keepDraft } from './draft';
import { GoodToKnow } from './GoodToKnow';
import { GuideSteps } from './GuideSteps';
import { ValueField } from './ValueField';
import type { Field, Values } from './values';

/** How to make a machine at a cloud: a few values, then each step with them filled in. Mesa connects to it at the end. */
export function GuidePage({ cloud: id, onView }: PageProps & { cloud: CloudId }) {
  const { known } = usePlace();
  const [draft, setDraft] = useState(() => draftFor(id));
  const cloud: Cloud = CLOUDS.find((each) => each.id === id) ?? CLOUDS[0];
  const values: Values = { ...draft.values, user: cloud.user ?? draft.values.user };
  const given = cloud.fields.every((field) => values[field]);
  /** What is not kept is asked for again before the page that was left. */
  const [asking, setAsking] = useState(draft.at > 1 && !given);
  const [removing, setRemoving] = useState(false);
  const top = useRef<HTMLHeadingElement>(null);

  const at = asking ? 1 : draft.at;
  const keep = (change: Partial<Draft>) => {
    const next = { ...draft, ...change };
    setDraft(next);
    keepDraft(next);
  };
  const put = (field: Field) => (value: string) =>
    keep({ values: { ...draft.values, [field]: value } });
  /** The new page is read from its top, by the eye and by a screen reader. */
  const fromTop = () =>
    requestAnimationFrame(() => {
      top.current?.closest('section[tabindex]')?.scrollTo(0, 0);
      top.current?.focus();
    });
  const go = (to: number) => {
    setAsking(false);
    if (!(asking && to > at)) keep({ at: to });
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
  const ready = given && !taken;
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
    <GuideSteps steps={list} from={from} values={values} ask={field('ip')} />
  );
  const heading = (text: string) => (
    <h3 ref={top} tabIndex={-1} className="font-medium text-base outline-none">
      {text}
    </h3>
  );
  return (
    <MachinePage
      title={`A machine at ${cloud.name}`}
      line="You can close this and go on later. Your place is kept."
      onBack={() => onView({ view: 'start' })}
      foot={
        <>
          {last && !removing && <RulesNotice company={known?.company} />}
          <div className="flex items-center justify-between gap-2">
            {given && cloud.remove && !removing ? (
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
                  {at > 1 && (
                    <Button variant="outline" onClick={() => go(at - 1)}>
                      Previous
                    </Button>
                  )}
                  {last ? (
                    <Button
                      disabled={!ready}
                      onClick={() => onView({ view: 'connect', to: values.name })}
                    >
                      Connect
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
      {!removing && (
        <NamedSteps
          steps={['Details', ...cloud.parts.map((each) => each.short)]}
          current={at - 1}
        />
      )}
      {at === 1 && !removing && (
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
          <Muted>It costs money every hour until you delete it, also when you do not use it.</Muted>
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
