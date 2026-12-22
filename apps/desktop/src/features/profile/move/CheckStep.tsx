import type { MovePlan, MoveReason } from '@mesa/core';
import { Fragment } from 'react';
import { Muted } from '@/components/Muted';
import { SegmentedControl } from '@/components/SegmentedControl';
import { MoveList } from './MoveList';
import { kindCounts, kindTitle } from './moveWords';
import { ProfileName } from './ProfileName';

/** What goes, what the person decides, what stays, and what the company gets: before anything is copied. */
export function CheckStep(props: {
  plan: MovePlan;
  /** Everything it asked about, also what the person took along since. */
  asked: readonly MoveReason[];
  take: readonly string[];
  onTake: (take: string[]) => void;
}) {
  const { plan, asked, take } = props;
  const { company } = plan;
  const name = <ProfileName name={plan.to.profile} />;
  const names = new Map([...plan.goes, ...asked].map((unit) => [unit.key, unit.title]));
  return (
    <>
      <ul aria-label="What goes" className="flex flex-wrap gap-1.5" data-testid="move-counts">
        {kindCounts(plan.goes).map((count) => (
          <li key={count} className="rounded-md border bg-card px-2 py-1 text-xs tabular-nums">
            {count}
          </li>
        ))}
      </ul>
      {asked.length > 0 && (
        <section className="space-y-2">
          <h3 className="text-sm font-medium">{asked.length} for you to decide</h3>
          <ul className="max-h-60 divide-y overflow-y-auto rounded-md border bg-card">
            {asked.map((unit) => (
              <li key={unit.key} className="flex items-center gap-3 px-3 py-2">
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm" title={unit.title}>
                    {unit.title}
                  </p>
                  <Muted size="xs" className="break-words">
                    {kindTitle(unit.kind)}: {unit.why}
                  </Muted>
                </div>
                <SegmentedControl
                  label={unit.title}
                  value={take.includes(unit.key) ? 'take' : 'leave'}
                  options={[
                    ['leave', 'Leave here'],
                    ['take', 'Take along'],
                  ]}
                  onChange={(value) =>
                    props.onTake(
                      value === 'take'
                        ? [...take, unit.key]
                        : take.filter((key) => key !== unit.key),
                    )
                  }
                />
              </li>
            ))}
          </ul>
        </section>
      )}
      <div className="space-y-1">
        <MoveList name="Still running, and stay until they end" items={plan.running} />
        <MoveList name="Stay here" items={plan.stays} />
        <MoveList name="Already there in another version, and left alone" items={plan.clashes} />
        <MoveList
          name="Set by your company"
          open
          items={[
            ...company.refused.map((unit) => ({
              ...unit,
              title: names.get(unit.key) ?? unit.key.replace(/^project:/, ''),
            })),
            ...company.locked.map(({ project, keys }) => ({
              key: `locked:${project}`,
              title: project,
              why: `your company sets ${keys.join(', ')}`,
            })),
          ]}
        />
        <MoveList
          name="Connect again there"
          items={plan.connect.map((title) => ({ key: title, title }))}
        />
      </div>
      {company.sends && (
        <div
          data-testid="move-company"
          className="space-y-1 rounded-md border border-state-waiting/40 bg-state-waiting/10 px-3 py-2 text-xs leading-5"
        >
          <p className="font-medium">Your company collects the activity record of {name}</p>
          <p>
            It is told that these projects came, and gets what you do there from now on. Records
            from before are held back until you say otherwise.
          </p>
          {plan.wholeVault && (
            <p className="font-medium">
              You copy the whole vault: your personal notes go into a work profile.
            </p>
          )}
        </div>
      )}
      <Muted size="xs" className="leading-5">
        Bots arrive paused and Automations off. Keys and sign-ins are never copied.
        {plan.notes.map((note) => (
          <Fragment key={note}> {note.charAt(0).toUpperCase() + note.slice(1)}.</Fragment>
        ))}
      </Muted>
    </>
  );
}
