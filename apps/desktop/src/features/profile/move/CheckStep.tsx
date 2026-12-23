import type { MovePlan, MoveReason } from '@mesa/core';
import { upperFirst } from '@mesa/core/browser';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { type Listed, MoveList } from './MoveList';
import { alongWords, kindIcon, kindName, listed, projectWords } from './moveWords';
import { PickList } from './PickList';
import { ProfileName } from './ProfileName';

/** What stays whatever the person says, each with why. */
function staying({ running, stays, clashes }: MovePlan): Listed[] {
  return [
    ...running.map((unit) => ({ ...unit, why: 'it still runs, and stays until it ends' })),
    ...stays,
    ...clashes.map((unit) => ({ ...unit, why: `another version is there already: ${unit.why}` })),
  ];
}

/** What the company decides about these projects there. */
function ruled({ company, goes }: MovePlan, asked: readonly MoveReason[]): Listed[] {
  const titles = new Map([...goes, ...asked].map((unit) => [unit.key, unit.title]));
  return [
    ...company.refused.map((unit) => ({
      ...unit,
      title: titles.get(unit.key) ?? unit.key.replace(/^project:/, ''),
    })),
    ...company.locked.map(({ project, keys }) => ({
      key: `project:${project}:locked`,
      title: project,
      why: `your company sets ${keys.join(', ')}`,
    })),
  ];
}

/** What goes, what the person decides, what stays, and what the company gets: before anything is copied. */
export function CheckStep(props: {
  plan: MovePlan;
  /** Everything it asked about, also what the person took along since. */
  asked: readonly MoveReason[];
  take: readonly string[];
  onTake: (take: string[]) => void;
}) {
  const { plan, asked } = props;
  const name = <ProfileName name={plan.to.profile} />;
  const along = alongWords(plan.goes);
  const titles = new Map(plan.goes.map((unit) => [unit.key, unit.title]));
  const projects = plan.projects.map((own) => titles.get(`project:${own}`) ?? own);
  return (
    <>
      <p className="break-words text-sm leading-6" data-testid="move-summary">
        <span className="font-medium">{projectWords(projects)}</span>
        {along ? <> will be copied, with {along}</> : ' will be copied'}.
      </p>
      {asked.length > 0 && (
        <section className="space-y-2" aria-label="Also copy these?">
          <div>
            <h3 className="text-sm font-medium">Also copy these?</h3>
            <Muted size="xs" className="leading-5">
              Mesa is not sure that they belong. They are left out unless you tick them.
            </Muted>
          </div>
          <PickList
            id="move-take"
            label="Also copy these?"
            all="Select all"
            items={asked.map((unit) => ({
              key: unit.key,
              title: unit.title,
              detail: `${kindName(unit.kind)}: ${unit.why}`,
              icon: kindIcon(unit.kind),
            }))}
            picked={props.take}
            onPick={props.onTake}
          />
        </section>
      )}
      {plan.company.sends && (
        <p
          data-testid="move-company"
          className="rounded-lg bg-state-waiting/10 px-3 py-2.5 text-xs leading-5"
        >
          <span className="font-medium">Your company sees the activity in {name}</span>: project
          names, sessions with their folder and branch, Mesa commands, decisions, cost, and who did
          it. Never your conversations or what your notes say. Older activity is held back. You can
          send it to your company's record later, in Settings &gt; Organization of {name}: Mesa
          first shows how much there is, and asks you.
          {plan.wholeVault && (
            <span className="block font-medium">
              Your personal notes are copied there too. Mesa does not send them to your company.
            </span>
          )}
        </p>
      )}
      <div className="space-y-1">
        <MoveList name="Everything that goes" items={plan.goes} />
        <MoveList name="What stays here" items={staying(plan)} />
        <MoveList name="Set by your company" open items={ruled(plan, asked)} />
        <FoldGroup name="Good to know" folded>
          <ul className="list-disc space-y-1 py-1 pl-10 text-xs leading-5 text-muted-foreground">
            {plan.connect.length > 0 && <li>Sign in there again to {listed(plan.connect)}.</li>}
            <li>Bots arrive paused, and Automations off.</li>
            <li>Keys and sign-ins are never copied.</li>
            <li>The folders with your code stay where they are.</li>
            {plan.notes.map((note) => (
              <li key={note} className="break-words">
                {upperFirst(note)}.
              </li>
            ))}
          </ul>
        </FoldGroup>
      </div>
    </>
  );
}
