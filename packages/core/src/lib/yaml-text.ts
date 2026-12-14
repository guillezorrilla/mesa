import { isMap, parseDocument, stringify, type Document } from 'yaml';
import { MesaError } from './result.js';

/**
 * YAML text as core reads and changes it, before any file, lock or schema (yaml-file.ts adds
 * those): the unit packages/core/rust/yaml is recorded against.
 */

// Position only: the parser's own message quotes source lines, which may hold a key value.
export function yamlDocument(file: string, text: string): Document {
  const doc = parseDocument(text);
  const pos = doc.errors[0]?.linePos?.[0];
  if (doc.errors.length) {
    const at = pos ? ` at line ${pos.line}, column ${pos.col}` : '';
    throw new MesaError('invalid_config', `${file}: not valid YAML${at}`);
  }
  return doc;
}

/** `file`'s text read as YAML, before its schema. */
export const yamlValue = (file: string, text: string): unknown => yamlDocument(file, text).toJS();

/**
 * One dotted path set in `file`'s text, or removed when `value` is undefined, keeping comments and
 * the order of the other keys: the value after and the new text.
 */
export function setYamlText(
  file: string,
  text: string,
  dotted: string,
  value: unknown,
): { value: unknown; text: string } {
  const doc = yamlDocument(file, text);
  const keys = dotted.split('.');
  if (value === undefined) {
    if (doc.hasIn(keys)) doc.deleteIn(keys);
    // A map the removal leaves empty goes too, so no `worktrees: {}` stays behind.
    for (let depth = keys.length - 1; depth > 0; depth--) {
      const parent = doc.getIn(keys.slice(0, depth), true);
      if (!isMap(parent) || parent.items.length) break;
      doc.deleteIn(keys.slice(0, depth));
    }
  } else {
    doc.setIn(keys, value);
    // A map written as `{}` stays a flow map when it gains entries; write it as a block instead.
    const parent = doc.getIn(keys.slice(0, -1), true);
    if (isMap(parent)) parent.flow = false;
  }
  return { value: doc.toJS(), text: doc.toString() };
}

/** `data` as YAML text under an optional header comment. */
export function yamlText(data: unknown, header?: string): string {
  const doc = parseDocument(stringify(data));
  if (header) doc.commentBefore = ` ${header}`;
  return doc.toString();
}
