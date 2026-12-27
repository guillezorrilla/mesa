import { File, Paths } from 'expo-file-system';
import { keptAnswers } from './keptAnswers';

/** The phone's kept answers, in the app's caches: never in a backup, as they hold sessions' text. */
export const macAnswers = keptAnswers((name) => new File(Paths.cache, name), Date.now);
