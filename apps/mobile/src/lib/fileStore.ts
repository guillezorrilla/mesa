import { File, Paths } from 'expo-file-system';
import { keptFile } from './keptFile';

/** A value kept (keptFile) in a file of the app's documents, for the app's life. */
export const fileStore = <T>(name: string, parse: (text: string) => T, empty: T) =>
  keptFile(new File(Paths.document, name), parse, empty);
