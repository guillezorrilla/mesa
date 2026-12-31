import type { ApiCheck, ApiJsonType, ApiRelation } from '@mesa/core/browser';

export const maxChecks = 32;
export const kinds: Record<ApiCheck['kind'], string> = {
  status: 'Status equals',
  statusIn: 'Status is one of',
  header: 'Header equals',
  headerContains: 'Header contains',
  jsonType: 'JSON type is',
  jsonEquals: 'JSON value equals',
  jsonContains: 'JSON value contains',
  jsonCompare: 'JSON number compares',
  jsonPointer: 'JSON contains path',
  bodyContains: 'Body contains',
  withinMs: 'Response within (ms)',
  not: 'Does not pass',
};
export const relations: Record<ApiRelation, string> = {
  above: 'is above',
  atLeast: 'is at least',
  below: 'is below',
  atMost: 'is at most',
  equal: 'is',
};
/** The checks that may be turned around: a comparison has its own opposite, and time has none. */
export const denied = (kind: ApiCheck['kind']) =>
  kind !== 'not' && kind !== 'withinMs' && kind !== 'jsonCompare';

/** A check as a row reads it: what it looks at, how it compares, and what it expects. */
export function wordsOf({
  kind,
  value,
}: ApiCheck): [subject: string, relation: string, expected?: string] {
  switch (kind) {
    case 'status':
      return ['Status code', 'equals', String(value)];
    case 'statusIn':
      return ['Status code', 'is one of', value];
    case 'bodyContains':
      return ['Body', 'contains', value];
    case 'withinMs':
      return ['Response time', 'within', `${value} ms`];
    case 'header':
      return value.equals ? [value.name, 'equals', value.equals] : [value.name, 'is present'];
    case 'headerContains':
      return [value.name, 'contains', value.contains];
    case 'jsonPointer':
      return [value, 'is present'];
    case 'jsonType':
      return [value.pointer || 'Body', 'is type', value.type];
    case 'jsonEquals':
      return [value.pointer || 'Body', 'equals', value.equals];
    case 'jsonContains':
      return [value.pointer || 'Body', 'contains', value.contains];
    case 'jsonCompare':
      return [
        `${value.length ? 'Length of ' : ''}${value.pointer || 'body'}`,
        relations[value.relation],
        String(value.than),
      ];
    case 'not': {
      const [subject, relation, expected] = wordsOf(value);
      return [subject, `not: ${relation}`, expected];
    }
  }
}

export const jsonTypes: ApiJsonType[] = ['object', 'array', 'string', 'number', 'boolean', 'null'];

export const keyOf = (check: ApiCheck) => JSON.stringify(check);

/** The rows whose check is neither one of `checks` nor in an earlier row. */
export function unseen<T extends { check: ApiCheck }>(rows: T[], checks: ApiCheck[]) {
  const seen = new Set(checks.map(keyOf));
  return rows.filter(({ check }) => {
    const key = keyOf(check);
    return !seen.has(key) && seen.add(key);
  });
}

/** A new check of `kind`, keeping the path when the old one had it. */
export function checkOf(kind: ApiCheck['kind'], from?: ApiCheck): ApiCheck {
  const pointer =
    from?.kind === 'jsonPointer'
      ? from.value
      : from?.kind === 'jsonType' ||
          from?.kind === 'jsonEquals' ||
          from?.kind === 'jsonContains' ||
          from?.kind === 'jsonCompare'
        ? from.value.pointer
        : '/id';
  switch (kind) {
    case 'status':
      return { kind, value: 200 };
    case 'statusIn':
      return { kind, value: '2xx' };
    case 'bodyContains':
      return { kind, value: '' };
    case 'withinMs':
      return { kind, value: 500 };
    case 'jsonPointer':
      return { kind, value: pointer };
    case 'header':
      return { kind, value: { name: 'content-type', equals: '' } };
    case 'headerContains':
      return { kind, value: { name: 'content-type', contains: 'application/json' } };
    case 'jsonType':
      return { kind, value: { pointer, type: 'string' } };
    case 'jsonEquals':
      return { kind, value: { pointer, equals: '""' } };
    case 'jsonContains':
      return { kind, value: { pointer, contains: '"text"' } };
    case 'jsonCompare':
      return { kind, value: { pointer, relation: 'above', than: 0 } };
    case 'not':
      return { kind, value: from && denied(from.kind) ? from : checkOf('jsonPointer', from) };
  }
}

const within = (n: number, min: number, max: number) => Number.isInteger(n) && n >= min && n <= max;
const badPath = (path: string) => !/^(\/([^~]|~[01])*)?$/.test(path) || path.length > 512;

/** What to correct as it is typed. Mesa's own rules have the last word when it runs or saves. */
export function problemOf({ kind, value }: ApiCheck): string | undefined {
  switch (kind) {
    case 'status':
      return within(value, 100, 599) ? undefined : 'Use a status from 100 to 599.';
    case 'statusIn':
      return value.split(',').every((code) => /^[1-5](\d\d|xx)$/.test(code.trim()))
        ? undefined
        : 'List statuses such as 200, 201 or 2xx.';
    case 'bodyContains':
      return value && new TextEncoder().encode(value).length <= 512
        ? undefined
        : 'Enter up to 512 bytes of text to find in the body.';
    case 'withinMs':
      return within(value, 1, 2 ** 32 - 1) ? undefined : 'Use a whole number of milliseconds.';
    case 'header':
      return /^[\w!#$%&'*+.^`|~-]+$/.test(value.name) ? undefined : 'Enter a valid header name.';
    case 'headerContains':
      if (!/^[\w!#$%&'*+.^`|~-]+$/.test(value.name)) return 'Enter a valid header name.';
      return value.contains ? undefined : 'Enter text to find in the header.';
    case 'jsonPointer':
      return !value || badPath(value) ? 'Use a path such as /items/0/id.' : undefined;
    case 'not':
      return denied(value.kind) ? problemOf(value) : 'Choose another check to turn around.';
    case 'jsonCompare':
      if (badPath(value.pointer))
        return 'Use a path such as /items/0/id, or leave it empty for the whole body.';
      return Math.abs(value.than) <= Number.MAX_SAFE_INTEGER ? undefined : 'Enter a number.';
    case 'jsonType':
    case 'jsonEquals':
    case 'jsonContains':
      if (badPath(value.pointer))
        return 'Use a path such as /items/0/id, or leave it empty for the whole body.';
      if (kind !== 'jsonType') {
        try {
          JSON.parse(kind === 'jsonEquals' ? value.equals : value.contains);
        } catch {
          return 'Use JSON for the value, such as 42, true or "open".';
        }
      }
  }
  return undefined;
}
