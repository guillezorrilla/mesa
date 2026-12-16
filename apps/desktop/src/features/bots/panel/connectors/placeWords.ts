import type { BotPlace } from '@mesa/core';

/** What each place calls a ticket and a label, and the account id a person would type there. */
const WORDS: Partial<Record<BotPlace['place'], { ticket: string; label: string; login: string }>> =
  {
    jira: { ticket: 'a ticket', label: 'Label', login: 'account id or email' },
    github: { ticket: 'an issue', label: 'Label', login: 'login' },
    clickup: { ticket: 'a task', label: 'Tag', login: 'email or user id' },
    linear: { ticket: 'an issue', label: 'Label', login: 'email' },
    bitbucket: { ticket: 'a ticket', label: 'Label', login: 'account id' },
  };
export const wordsOf = (place: BotPlace['place']) =>
  WORDS[place] ?? { ticket: 'a ticket', label: 'Label', login: 'login' };

/** The asker that stands for whoever tags a ClickUp task, which does not say who did. */
const TAGS = 'clickup:tags';

/** How many people can ask in `place`, the person among them. */
export const peopleWords = ({ askers }: Pick<BotPlace, 'askers'>) => {
  const others = askers.filter((asker) => asker !== TAGS).length;
  return others ? `${others + 1} people` : 'Only you';
};

/** An asker as its chip reads in `place`: one kept for every place says so. */
export const askerWords = (asker: string, place: string) => {
  if (asker === TAGS) return 'anyone who tags';
  return asker.startsWith(`${place}:`)
    ? asker.slice(place.length + 1)
    : `${asker} (in every place)`;
};

/** `askers` with the logins typed in `text`, each for `place` only. */
export const withAskers = (askers: readonly string[], text: string, place: string) => {
  const typed = text
    .split(',')
    .map((each) => each.trim().replace(/^@/, ''))
    .filter(Boolean)
    .map((login) => (login.startsWith(`${place}:`) ? login : `${place}:${login}`));
  return [...askers, ...typed].join(',');
};
