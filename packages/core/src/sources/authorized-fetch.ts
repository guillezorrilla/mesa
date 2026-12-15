import { MesaError } from '../lib/result.js';
import { SOURCES, type SourceId } from './sources.js';

/**
 * A call the connection's token has no scope for: one connected before Mesa asked for it. Only
 * a new sign-in grants it, so the connection stays usable for everything else (#693).
 */
export const scopeError = (source: SourceId) =>
  new MesaError(
    'invalid_config',
    `${SOURCES[source].label} needs reconnecting to allow this: run mesa sources connect ${source}`,
    { connect: source },
  );
