import type { CompanyLibrary } from '@mesa/core';
import { command } from './spec';

/** The profile's Company library (CONTEXT.md). */
export const libraryCommands = {
  /** Looks for a newer approved version and uses it when it passes every check. */
  'library.take': command<CompanyLibrary>('library', 'take'),
};
