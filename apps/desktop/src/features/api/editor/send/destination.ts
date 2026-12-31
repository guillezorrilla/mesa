import type { ApiPair, ApiRequest } from '@mesa/core/browser';
import { destinationOf, isProgram } from '../../protocol/client';
import { effectiveVariables } from '../variables/scope';
import { placeholder } from './sendDetails';

/** The origin, file or command a request goes to, or '' while a value is missing. */
export function destinationFor(
  { url, client }: Pick<ApiRequest, 'url' | 'client'>,
  variables: ApiPair[],
  inputs: Record<string, string> = {},
  omit?: string,
) {
  // A command is confirmed as it is written. A URL would show it normalized.
  if (client && isProgram(client, url)) return url.trim();
  const known = effectiveVariables(variables);
  const filled = url.trim().replace(placeholder, (_, raw: string) => {
    const key = raw.trim();
    if (key === omit) return '';
    return Object.hasOwn(inputs, key) ? (inputs[key] ?? '') : (known.get(key)?.row.value ?? '');
  });
  // A base URL can be one of the missing values.
  return URL.canParse(filled) ? destinationOf(client, new URL(filled)) : '';
}
