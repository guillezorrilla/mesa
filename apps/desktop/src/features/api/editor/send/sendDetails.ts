import type { ApiAuthorization, ApiPair, ApiRequest } from '@mesa/core/browser';
import { effectiveVariables, needsValue } from '../variables/scope';
import { isAuth } from './authorization';

/** Values Mesa makes for each send, by the names Postman gives them. */
const generated = new Set(['$guid', '$randomUUID', '$timestamp', '$isoTimestamp', '$randomInt']);

export const placeholder = /\{\{([^{}]+)\}\}/g;

export function namesIn(field: string) {
  return Array.from(field.matchAll(placeholder), (match) => match[1]?.trim());
}

function missingNames(request: ApiRequest, variables: ApiPair[]) {
  const known = effectiveVariables(variables);
  const fields = [
    request.url,
    request.body,
    ...(request.bodyDraft?.mode === 'form-data'
      ? (request.bodyDraft.multipart?.flatMap((row) =>
          !row.enabled ? [] : row.file ? [row.key] : [row.key, row.value],
        ) ?? [])
      : []),
    ...request.headers.filter((h) => h.enabled).flatMap((h) => [h.key, h.value]),
  ];
  const names = new Set<string>();
  for (const field of fields) {
    for (const key of namesIn(field)) {
      if (key && !generated.has(key) && needsValue(known.get(key)?.row.value)) names.add(key);
    }
  }
  // An unrelated environment default must never silently become a credential.
  for (const header of request.headers.filter(isAuth)) {
    for (const key of namesIn(header.value)) if (key) names.add(key);
  }
  return [...names];
}

export function sendDetails(
  request: ApiRequest,
  variables: ApiPair[],
  authorization?: ApiAuthorization,
) {
  const inherited = Object.entries(authorization ?? {})
    .filter(
      ([folder]) => !folder || request.folder === folder || request.folder.startsWith(`${folder}/`),
    )
    .sort(([a], [b]) => b.length - a.length)[0];

  const rule = request.auth === 'inherit' ? inherited?.[1] : request.auth;
  const scheme =
    typeof rule === 'string' && rule !== 'blocked' && rule !== 'none' ? rule : undefined;
  const effective =
    typeof rule === 'object' ? { ...request, headers: [...request.headers, rule] } : request;
  return { inherited, scheme, names: missingNames(effective, variables) };
}
