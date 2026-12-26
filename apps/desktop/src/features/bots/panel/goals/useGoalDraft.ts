import type { BotGoal, BotGoalState } from '@mesa/core';
import { useState } from 'react';
import { useRun } from '@/lib/calls/useCommand';
import type { GoalMove, MilestoneFields } from '@/lib/client/bots/botWork';

/** One milestone in the form: its fields as typed, and where Save moves it. */
export type DraftRow = MilestoneFields & {
  key: string;
  /** None for one the bot does not have yet. */
  id?: string;
  state: BotGoalState;
  move?: GoalMove;
  /** Its fields as the record has them. */
  was?: MilestoneFields;
};

const fieldsOf = ({ text, measure, target }: MilestoneFields): MilestoneFields => ({
  text: text.trim(),
  measure: measure.trim(),
  target: target.trim(),
});
const differs = (row: DraftRow) =>
  JSON.stringify(fieldsOf(row)) !== JSON.stringify(row.was && fieldsOf(row.was));

/**
 * The goal's form: its text and its milestones as they are typed. Save runs one command per
 * change; what went through before a refused one stays done, and the form keeps the rest.
 */
export function useGoalDraft(bot: string, goal: BotGoal) {
  const run = useRun();
  const [text, setText] = useState(goal.text);
  const [savedText, setSavedText] = useState(goal.text);
  const [rows, setRows] = useState<readonly DraftRow[]>(() =>
    goal.milestones.map(({ id, text, measure, target = '', state }) => {
      const was = { text, measure, target };
      return { key: id, id, state, was, ...was };
    }),
  );
  const change = (key: string, next: Partial<DraftRow>) =>
    setRows((all) => all.map((row) => (row.key === key ? { ...row, ...next } : row)));
  const drop = (key: string) => setRows((all) => all.filter((row) => row.key !== key));
  const complete = rows.every(
    (row) => row.move === 'remove' || (row.text.trim() && row.measure.trim()),
  );
  const saveRow = async (row: DraftRow) => {
    const { key } = row;
    if (row.move === 'remove') {
      if (row.id && !(await run('bots.milestoneMove', { name: bot, id: row.id, to: 'remove' })))
        return false;
      drop(key);
      return true;
    }
    const fields = fieldsOf(row);
    let { id } = row;
    if (!id) {
      const added = await run('bots.milestoneAdd', { name: bot, goal: goal.id, ...fields });
      if (!added) return false;
      id = added.milestone.id;
    } else if (differs(row) && !(await run('bots.milestoneEdit', { name: bot, id, ...fields })))
      return false;
    change(key, { id, was: fields });
    if (row.move && !(await run('bots.milestoneMove', { name: bot, id, to: row.move })))
      return false;
    change(key, { move: undefined });
    return true;
  };
  return {
    text,
    setText,
    rows,
    change,
    drop,
    add: () =>
      setRows((all) => [
        ...all,
        {
          key: `new-${Date.now()}-${all.length}`,
          state: 'active',
          text: '',
          measure: '',
          target: '',
        },
      ]),
    ready: Boolean(text.trim()) && complete,
    /** Whether all of it was saved. */
    save: async () => {
      if (text.trim() !== savedText) {
        if (!(await run('bots.goalEdit', { name: bot, id: goal.id, text: text.trim() })))
          return false;
        setSavedText(text.trim());
      }
      for (const row of rows) if (!(await saveRow(row))) return false;
      return true;
    },
  };
}
