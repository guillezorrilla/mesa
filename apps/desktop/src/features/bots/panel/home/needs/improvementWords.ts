import type { BotImprovement, BotImprovements } from '@mesa/core';
import { upperFirst } from '@mesa/core/browser';

const lower = (text: string) => text.charAt(0).toLowerCase() + text.slice(1);
/** The rule, check-in or Skill a part is of, by name; else what the part is. */
const nameOf = ({ part, title }: BotImprovement) =>
  part.includes(':') ? part.slice(part.indexOf(':') + 1) : lower(title);

/** What the company's change is, as the question to the person. */
export const improvementTitle = (row: BotImprovement) =>
  row.yours !== null || row.theirs === null
    ? row.title
    : row.part.startsWith('rule:')
      ? `A new rule: ${nameOf(row)} (${row.theirs})`
      : row.part.startsWith('check-in:')
        ? `A new check-in: ${nameOf(row)} (${row.theirs})`
        : row.part.startsWith('skill:')
          ? `A Skill to use: ${nameOf(row)}`
          : row.title;

/** How many of its changes wait, are in and were left alone, in one line. */
export const improvementCounts = ({ waits, changed, kept }: BotImprovements) =>
  upperFirst(
    [
      waits.length > 0 && `${waits.length} ${waits.length === 1 ? 'needs' : 'need'} your yes`,
      changed.length > 0 && `${changed.length} changed by itself`,
      kept.length > 0 && `${kept.length} of yours kept`,
    ]
      .filter(Boolean)
      .join(', '),
  );

/** The button that says yes to it. */
export const improvementYes = (row: BotImprovement) =>
  row.theirs === null
    ? `Take out ${nameOf(row)}`
    : row.yours === null
      ? `Add ${nameOf(row)}`
      : 'Use theirs';

/** Whether a yes can have the bot run more, or cost more. */
export const spends = ({ part }: BotImprovement) => /^(rule:|check-in:|runs-on$|goals$)/.test(part);
